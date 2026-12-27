// Opt-in integration job for a fresh, disposable, isolated Wiki.js 3.10.0 site.
// Never point a production publisher at this test. All requests stay on loopback.
import assert from 'node:assert/strict'
import { execFileSync, spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import { createRequire } from 'node:module'
import { tmpdir } from 'node:os'
import path from 'node:path'

const { chromium } = createRequire(import.meta.url)('playwright-core')
const env = process.env
assert(env.WIKI_TRIAL_EMAIL && env.WIKI_TRIAL_PASSWORD && /^\d{2,5}$/.test(env.WIKI_PORT))
const origin = 'http://127.0.0.1:' + env.WIKI_PORT
const dest = 'operations/retry-delivery'
const binary = path.resolve(env.OPENCTX_BIN || 'target/debug/openctx')
const readback = path.resolve('scripts/wiki_readback.py')
const cwd = fs.mkdtempSync(path.join(tmpdir(), 'openctx-wiki-'))
fs.cpSync('fixtures/wiki', cwd, { recursive: true })
const file = name => path.join(cwd, name)
const put = (name, data) => fs.writeFileSync(file(name), JSON.stringify(data))
const sha = data => createHash('sha256').update(data).digest('hex')
const cli = (...args) => JSON.parse(execFileSync(binary, ['wiki', ...args, '--as-of',
  '2026-12-01T00:00:00Z', '--permissions', 'permissions.toml', '--format', 'json'], { cwd }))

function prepare(before, after) {
  if (before) {
    const source = file('knowledge/rules/retry.md')
    const previous = fs.readFileSync(source, 'utf8')
    const text = previous.replaceAll(before, after)
    fs.writeFileSync(source, text)
    const permissions = file('permissions.toml')
    fs.writeFileSync(permissions, fs.readFileSync(permissions, 'utf8').replaceAll(sha(previous), sha(text)))
  }
  put('draft', cli('draft', '--page', 'delivery-retries', '--locale', 'en'))
  assert(cli('validate', '--draft', 'draft').valid)
}

function propose(...opts) {
  const update = cli('reconcile', '--draft', 'draft', '--current', 'live', ...opts)
  put('update', update)
  return update
}

function verify(baseline, shouldPass = true) {
  const result = spawnSync('python3', [readback, '--update', 'update', '--live', 'live',
    '--render', 'render', '--out', baseline], { cwd })
  assert.equal(result.status, shouldPass ? 0 : 1)
  assert.equal(fs.existsSync(file(baseline)), shouldPass)
}

const browser = await chromium.launch({ executablePath: env.CHROMIUM })
try {
  const ctx = await browser.newContext({ viewport: { width: 1600, height: 1000 } })
  await ctx.grantPermissions(['clipboard-write'], { origin })
  await ctx.route('**/*', route => new URL(route.request().url()).origin === origin
    ? route.continue() : route.abort())
  const page = await ctx.newPage()
  page.setDefaultTimeout(15000)
  const wait = ms => page.waitForTimeout(ms)
  await page.goto(origin + '/login')
  await page.locator('input[type=text]').fill(env.WIKI_TRIAL_EMAIL)
  await page.locator('input[type=password]').fill(env.WIKI_TRIAL_PASSWORD)
  const auth = page.waitForResponse(r => r.url().endsWith('/auth/login'))
  await page.getByText('Log In', { exact: true }).click()
  const api = (await auth).url().replace(/\/auth\/login$/, '/pages')
  assert(api.startsWith(origin + '/_api/sites/'))
  await page.waitForURL(origin + '/')
  await page.goto(origin + '/' + dest)
  await page.getByText('This page does not exist yet.', { exact: true }).waitFor()
  put('live', { schema: 'wiki-live.v1', state: 'absent', locale: 'en', path: dest })
  prepare()
  const creation = propose('--create')
  assert.equal(creation.operation, 'create')
  const title = creation.candidate.title
  let endpoint

  // Use the real Markdown editor and save confirmation, including the missing-folder dialog.
  async function save(markdown, create = false) {
    if (create) {
      await page.getByText(/^Create Page$/i).first().click()
      const choose = page.getByText('Using the Markdown Editor')
      await choose.or(page.locator('.monaco-editor')).first().waitFor()
      if (await choose.isVisible()) await choose.click()
      await page.locator('.monaco-editor').waitFor()
      await page.locator('[aria-label="Title"]').first().fill(title)
    } else {
      await page.goto(origin + '/' + dest)
      await page.getByText('Edit', { exact: true }).first().click()
      await page.locator('.monaco-editor').waitFor()
    }
    await wait(800)
    await page.locator('.monaco-editor .view-lines').click({ position: { x: 45, y: 10 } })
    await page.keyboard.press('Control+a')
    await page.evaluate(text => navigator.clipboard.writeText(text), markdown)
    await page.keyboard.press('Control+v')
    await wait(800)
    const response = page.waitForResponse(r => r.url() === (create ? api : endpoint) &&
      r.request().method() === (create ? 'POST' : 'PATCH'))
    if (create) {
      await page.getByText('Create Page', { exact: true }).click()
      const folder = page.waitForResponse(r => r.url().endsWith('/tree/folders') && r.ok())
      await page.getByText(/^Create Folder$/i).last().click()
      await folder
      await wait(800)
    } else {
      await page.getByRole('button', { name: 'Save and Close', exact: true }).click()
    }
    await page.getByText(/^Save$/i).last().click()
    const saved = await response
    assert(saved.ok())
    if (create) {
      const article = (await saved.json()).page
      assert.equal(article.path, dest)
      endpoint = api + '/' + article.id
    }
    await page.waitForURL(origin + '/' + dest)
    await wait(400)
  }

  async function observe() {
    const response = await ctx.request.get(endpoint + '?withContent=true')
    assert(response.ok())
    const p = await response.json()
    assert.equal(p.editor, 'markdown')
    assert.equal(p.path, dest)
    const key = { path: p.path, locale: p.locale, remote_id: p.id, revision: p.updatedAt }
    put('live', { schema: 'wiki-live.v1', state: 'present', ...key,
      title: p.title, markdown: p.content, sha256: sha(p.content) })
    put('render', { schema: 'wiki-render.v1', ...key, html: p.render })
    return p
  }

  await save(creation.candidate.markdown, true)
  const first = await observe()
  verify('base')
  const note = 'Call the dispatch team before retrying a batch.'
  await save(first.content.replace('## Team notes\n\n', '## Team notes\n\n' + note + '\n\n'))
  const edited = await observe()
  assert(edited.content.includes(note))
  prepare('evt-42', 'evt-73')
  const patch = propose('--base', 'base')
  assert.equal(patch.operation, 'patch')
  assert.equal(patch.expected_revision, edited.updatedAt)
  assert.equal(patch.candidate.markdown, edited.content.replaceAll('evt-42', 'evt-73'))
  await save(patch.candidate.markdown)
  const second = await observe()
  verify('second')
  assert.equal(propose('--base', 'second').operation, 'skip')
  await page.reload()
  await page.getByText(note, { exact: true }).waitFor()
  await page.locator('code').filter({ hasText: 'evt-73' }).first().waitFor()
  await page.locator('a[href="#which-id-to-use"]').first().click()
  await page.locator('#which-id-to-use').first().waitFor()
  console.log('Verified source, render, locale, link, preserved note and identical replay')

  prepare('evt-73', 'evt-94')
  const next = propose('--base', 'second')
  assert.equal(next.operation, 'patch')
  const write = data => ctx.request.patch(endpoint, { headers: { origin }, data })
  // Failure and stale rendering are deliberately injected on this disposable page.
  const refused = await write({ title: '' })
  assert.equal(refused.status(), 400)
  assert.equal((await observe()).updatedAt, second.updatedAt)
  verify('failed', false)
  assert((await write({ content: next.candidate.markdown })).ok())
  const stale = await observe()
  assert.equal(stale.content, next.candidate.markdown)
  assert.equal(stale.render, second.render)
  verify('stale', false)
  console.log('Rejected a failed save and a stale rendered page')

  await save(second.content.replaceAll('evt-73', 'evt-human'))
  await observe()
  assert.deepEqual(propose('--base', 'second').reasons, ['both_changed'])
  await save(second.content.replace('<!-- openctx:end decision -->', ''))
  await observe()
  assert.deepEqual(propose('--base', 'second').reasons, ['ambiguous_markers'])
  fs.writeFileSync(file('permissions.toml'), 'grants=[]\n')
  const alert = propose('--base', 'second')
  assert.equal(alert.operation, 'restrict')
  assert(alert.alert_owner && !JSON.stringify(alert).includes('evt-'))
  console.log('Blocked simultaneous edits, missing markers and revoked evidence')
} finally {
  await browser.close()
  fs.rmSync(cwd, { recursive: true, force: true })
}
