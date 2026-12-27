"""Only the tool-call and end-of-turn frames needed by the synthetic transport job."""

import gzip
from http.server import BaseHTTPRequestHandler
import io
import json
import time


def compact(data):
    return json.dumps(data, separators=(",", ":"))


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def begin(self, stream=False):
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream" if stream else "application/json")
        self.end_headers()

    def send_json(self, data):
        self.wfile.write(compact(data).encode())

    def event(self, data, named=False):
        if named:
            self.wfile.write(f"event: {data['type']}\n".encode())
        self.wfile.write(f"data: {compact(data)}\n\n".encode())

    def do_GET(self):
        self.begin()
        self.send_json(dict(data=[], models=[]))

    def do_POST(self):
        limit = 4 << 20
        size = int(self.headers.get("Content-Length", 0))
        if not 0 < size <= limit:
            self.send_error(413)
            return
        data = self.rfile.read(size)
        if self.headers.get("Content-Encoding") == "gzip":
            with gzip.GzipFile(fileobj=io.BytesIO(data)) as body:
                data = body.read(limit+1)
        if len(data) > limit:
            self.send_error(413)
            return
        if "count_tokens" in self.path:
            self.begin()
            self.send_json(dict(input_tokens=200))
            return
        req = json.loads(data)
        action, args, tag = self.server.step(req)
        stream = bool(req.get("stream"))
        self.begin(stream)
        if "/messages" in self.path:
            self.messages(req["model"], stream, tag, action, args)
        elif "/responses" in self.path:
            self.send_responses(tag, action, args)
        else:
            self.chat(req["model"], stream, tag, action, args)

    def messages(self, model, stream, tag, action, args):
        if action:
            block = dict(type="tool_use", id=tag, name=action, input={})
            delta = dict(type="input_json_delta", partial_json=compact(args))
        else:
            block = dict(type="text", text="")
            delta = dict(type="text_delta", text="done")
        msg = dict(type="message", id="msg_01", role="assistant", model=model, content=[],
                   stop_reason=None, stop_sequence=None, usage=dict(input_tokens=100, output_tokens=0))
        stop = "tool_use" if action else "end_turn"
        if not stream:
            block.update(dict(input=args) if action else dict(text="done"))
            self.send_json(dict(msg, content=[block], stop_reason=stop))
            return
        for frame in [dict(type="message_start", message=msg),
                      dict(type="content_block_start", index=0, content_block=block),
                      dict(type="content_block_delta", index=0, delta=delta),
                      dict(type="content_block_stop", index=0),
                      dict(type="message_delta", delta=dict(stop_reason=stop, stop_sequence=None),
                           usage=dict(output_tokens=10)), dict(type="message_stop")]:
            self.event(frame, named=True)

    def send_responses(self, tag, action, args):
        if action:
            item = dict(type="function_call", call_id=tag, id="fc_"+tag, name=action,
                        arguments=compact(args))
            if action == "openctx_pack":
                item["namespace"] = "mcp__openctx"
        else:
            item = dict(type="message", role="assistant", id="msg_"+tag,
                        content=[dict(type="output_text", text="done", annotations=[])])
        response = dict(id="resp_"+tag, object="response", status="completed", output=[item],
                        usage=dict(input_tokens=100, output_tokens=10, total_tokens=110))
        for frame in [dict(type="response.created", response=dict(id=response["id"], status="in_progress", output=[])),
                      dict(type="response.output_item.added", item=item, output_index=0),
                      dict(type="response.output_item.done", item=item, output_index=0),
                      dict(type="response.completed", response=response)]:
            self.event(frame, named=True)

    def chat(self, model, stream, tag, action, args):
        body = dict(role="assistant")
        if action:
            body["tool_calls"] = [dict(index=0, type="function", id=tag,
                                       function=dict(name=action, arguments=compact(args)))]
        else:
            body["content"] = "done"
        base = dict(id=tag, object="chat.completion.chunk", created=int(time.time()), model=model)
        stop = "tool_calls" if action else "stop"
        if not stream:
            self.send_json(dict(base, object="chat.completion",
                                choices=[dict(index=0, message=body, finish_reason=stop)]))
            return
        for delta, reason in [(body, None), ({}, stop)]:
            self.event(dict(base, choices=[dict(index=0, delta=delta, finish_reason=reason)]))
        self.wfile.write(b"data: [DONE]\n\n")
