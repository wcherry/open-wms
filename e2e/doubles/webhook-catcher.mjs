// A webhook receiver for the end-to-end tests: records every POST it gets, and lists them.
//   POST /<anything>   → 200, recorded (path, headers, body)
//   GET  /requests     → the recorded requests, oldest first
//   DELETE /requests   → forget them
import http from 'node:http';

const received = [];

http
  .createServer((req, res) => {
    let body = '';
    req.on('data', (chunk) => (body += chunk));
    req.on('end', () => {
      if (req.url === '/requests' && req.method === 'GET') {
        res.writeHead(200, { 'Content-Type': 'application/json' });
        res.end(JSON.stringify(received));
      } else if (req.url === '/requests' && req.method === 'DELETE') {
        received.length = 0;
        res.writeHead(204).end();
      } else if (req.method === 'POST') {
        received.push({ path: req.url, headers: req.headers, body, at: new Date().toISOString() });
        res.writeHead(200, { 'Content-Type': 'application/json' });
        res.end('{"ok":true}');
      } else {
        res.writeHead(404).end();
      }
    });
  })
  .listen(8080, () => console.log('webhook catcher on 8080'));
