"""Talk to `scene-cli mcp` as an agent does."""
import json
import subprocess


class Client:
    def __init__(self, program, folder, *args):
        self.log = (folder/'mcp.log').open('w')
        self.program = subprocess.Popen([program, 'mcp', *args], cwd=folder, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.log, text=True)
        self.last = 0
        self.request('initialize', protocolVersion='2025-06-18', capabilities={}, clientInfo=dict(name='verification', version='1'))
        self.send(dict(method='notifications/initialized'))

    def send(self, message):
        self.program.stdin.write(json.dumps(dict(jsonrpc='2.0', **message))+'\n')
        self.program.stdin.flush()

    def request(self, method, **params):
        self.last += 1
        self.send(dict(id=self.last, method=method, params=params))
        for line in self.program.stdout:
            message = json.loads(line)
            if message.get('id') == self.last:
                return message
        raise RuntimeError(f'scene-cli stopped. See {self.log.name}')

    def __call__(self, tool, **arguments):
        answer = self.request('tools/call', name=tool, arguments=arguments)
        if 'error' in answer:
            raise RuntimeError(f"{tool}: {answer['error']}")
        result = answer['result']
        content = json.loads(result['content'][0]['text'])
        if result.get('isError'):
            raise RuntimeError(f'{tool}: {content}')
        return content

    def __enter__(self):
        return self

    def __exit__(self, kind, *_):
        try:
            self.program.stdin.close()
            self.program.wait(60)
        except (OSError, subprocess.TimeoutExpired):
            # The error in the block is the useful one, if there is one.
            self.program.kill()
            self.program.wait()
            if kind is None:
                raise
        finally:
            self.program.stdout.close()
            self.log.close()
