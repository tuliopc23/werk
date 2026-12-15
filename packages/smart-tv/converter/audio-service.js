/*
 * Werk's local audio service for Samsung TVs: a loopback server on
 * 127.0.0.1:2715 that runs the vendored transcoder (runtime/audio-transcode.cjs,
 * from NuvioMedia/NuvioTVSmart, GPL-3.0; see NOTICE.md). The routes follow
 * Nuvio's Tizen service host (services/tizen/runtime/tx3g-subtitle-service.cjs),
 * with the subtitle routes left out.
 *
 * Written for the TV's Node 4.4.3 service runtime: ES5 only, no arrow functions,
 * no template literals, no URL class.
 */
var http = require('http');
var urlModule = require('url');

// Tizen 5's service runtime is Node 4.4.3, which lacks the Buffer and stream
// methods the transcoder calls. Installed before the transcoder is loaded.
require('./runtime/node-runtime-compat.cjs')({
  Buffer: Buffer,
  stream: require('stream'),
});

var PORT = 2715;
var transcode = null;
var server = null;

function transcoder() {
  if (!transcode) transcode = require('./runtime/audio-transcode.cjs');
  return transcode;
}

function sendJson(response, statusCode, payload) {
  var body = JSON.stringify(payload || {});
  response.writeHead(statusCode, {
    'Content-Type': 'application/json; charset=utf-8',
    'Content-Length': Buffer.byteLength(body, 'utf8'),
    'Access-Control-Allow-Origin': '*',
    'Cache-Control': 'no-store',
  });
  response.end(body);
}

function number(value, fallback) {
  var parsed = Number(value);
  return isFinite(parsed) ? parsed : fallback;
}

// Only the TV's own page may reach the service.
function isLoopback(request) {
  var socket = request.socket || request.connection;
  var address = String((socket && socket.remoteAddress) || '')
    .trim()
    .toLowerCase();
  address = address.split('%', 1)[0].replace(/^::ffff:/, '');
  return address === '::1' || /^127(?:\.\d{1,3}){3}$/.test(address);
}

function handle(request, response) {
  if (!isLoopback(request)) {
    sendJson(response, 403, { returnValue: false, errorCode: 'FORBIDDEN' });
    return;
  }
  if (request.method === 'OPTIONS') {
    response.writeHead(204, {
      'Access-Control-Allow-Origin': '*',
      'Access-Control-Allow-Methods': 'GET,POST,OPTIONS',
      'Access-Control-Allow-Headers': 'Content-Type',
    });
    response.end();
    return;
  }
  var parsed = urlModule.parse(request.url || '/', true);
  var path = parsed.pathname || '';

  if (path === '/ping') {
    sendJson(response, 200, { returnValue: true, service: 'werk-audio' });
    return;
  }

  if (path === '/audio-transcode-create') {
    var sourceUrl = String(parsed.query.url || '').trim();
    if (!/^https?:\/\//i.test(sourceUrl)) {
      sendJson(response, 400, {
        returnValue: false,
        errorCode: 'INVALID_REQUEST',
      });
      return;
    }
    var created;
    try {
      created = transcoder().createSession({
        url: sourceUrl,
        trackNumber: number(parsed.query.trackNumber, 0),
        trackIndex: number(parsed.query.trackIndex, -1),
        ahead: number(parsed.query.ahead, 8),
      });
    } catch (error) {
      sendJson(response, 500, {
        returnValue: false,
        errorCode: 'AUDIO_TRANSCODE_FAILED',
      });
      return;
    }
    created.then(
      function (result) {
        result.returnValue = true;
        sendJson(response, 200, result);
      },
      function (error) {
        sendJson(response, 422, {
          returnValue: false,
          errorCode: 'AUDIO_TRANSCODE_FAILED',
          errorText: String(
            (error && error.message) || error || 'Audio conversion unavailable'
          ),
        });
      }
    );
    return;
  }

  if (path === '/audio-transcode-stop') {
    if (transcode) transcode.stop(String(parsed.query.id || ''));
    sendJson(response, 200, { returnValue: true });
    return;
  }

  if (path.indexOf('/audio-transcode/') === 0) {
    var served;
    try {
      served = transcoder().handle(request, response);
    } catch (error) {
      served = false;
    }
    if (!served && !response.headersSent) {
      response.writeHead(404);
      response.end();
    }
    return;
  }

  sendJson(response, 404, { returnValue: false, errorCode: 'NOT_FOUND' });
}

function start(port) {
  if (server) return server;
  server = http.createServer(handle);
  server.on('error', function (error) {
    console.warn(
      '[Werk audio] local service unavailable',
      error && error.message ? error.message : error
    );
  });
  server.listen(Number(port || PORT), '127.0.0.1');
  return server;
}

start();

module.exports = { start: start, handle: handle };
