"use strict";
"use strict";
var __defProp = Object.defineProperty;
var __defProps = Object.defineProperties;
var __getOwnPropDescs = Object.getOwnPropertyDescriptors;
var __getOwnPropNames = Object.getOwnPropertyNames;
var __getOwnPropSymbols = Object.getOwnPropertySymbols;
var __hasOwnProp = Object.prototype.hasOwnProperty;
var __propIsEnum = Object.prototype.propertyIsEnumerable;
var __pow = Math.pow;
var __defNormalProp = (obj, key, value) => key in obj ? __defProp(obj, key, { enumerable: true, configurable: true, writable: true, value }) : obj[key] = value;
var __spreadValues = (a, b) => {
  for (var prop in b || (b = {}))
    if (__hasOwnProp.call(b, prop))
      __defNormalProp(a, prop, b[prop]);
  if (__getOwnPropSymbols)
    for (var prop of __getOwnPropSymbols(b)) {
      if (__propIsEnum.call(b, prop))
        __defNormalProp(a, prop, b[prop]);
    }
  return a;
};
var __spreadProps = (a, b) => __defProps(a, __getOwnPropDescs(b));
var __commonJS = (cb, mod) => function __require() {
  try {
    return mod || (0, cb[__getOwnPropNames(cb)[0]])((mod = { exports: {} }).exports, mod), mod.exports;
  } catch (e) {
    throw mod = 0, e;
  }
};
var __async = (__this, __arguments, generator) => {
  return new Promise((resolve, reject) => {
    var fulfilled = (value) => {
      try {
        step(generator.next(value));
      } catch (e) {
        reject(e);
      }
    };
    var rejected = (value) => {
      try {
        step(generator.throw(value));
      } catch (e) {
        reject(e);
      }
    };
    var step = (x) => x.done ? resolve(x.value) : Promise.resolve(x.value).then(fulfilled, rejected);
    step((generator = generator.apply(__this, __arguments)).next());
  });
};

// packages/smart-tv/converter/src/bitmapSubtitles.js
var require_bitmapSubtitles = __commonJS({
  "packages/smart-tv/converter/src/bitmapSubtitles.js"(exports2, module2) {
    "use strict";
    var urlModule = require("url");
    var http = require("http");
    var https = require("https");
    var net = require("net");
    var zlib = require("zlib");
    var legacyTrustedCaList;
    function legacyTrustedCa() {
      var version = typeof process !== "undefined" && process.versions && process.versions.node || "";
      var major = Number(String(version).split(".")[0]) || 0;
      if (!(major > 0 && major < 6)) return null;
      if (legacyTrustedCaList === void 0) {
        legacyTrustedCaList = null;
        try {
          var pem = require("fs").readFileSync(
            require("path").join(__dirname, "..", "..", "plugin-ca.pem"),
            "utf8"
          );
          legacyTrustedCaList = pem.match(/-----BEGIN CERTIFICATE-----[\s\S]+?-----END CERTIFICATE-----/g) || null;
        } catch (_) {
          legacyTrustedCaList = null;
        }
      }
      return legacyTrustedCaList;
    }
    function parseUrl2(input2, base) {
      if (typeof urlModule.URL === "function") {
        return base ? new urlModule.URL(input2, base) : new urlModule.URL(input2);
      }
      var resolved = base ? urlModule.resolve(
        typeof base === "string" ? base : String(base.href || ""),
        String(input2 || "")
      ) : String(input2 || "");
      var legacy = urlModule.parse(resolved);
      if (!legacy || !legacy.protocol || !legacy.hostname) {
        throw new TypeError("Invalid URL");
      }
      return legacy;
    }
    var HEADER_PROBE_BYTES = 2 * 1024 * 1024;
    var CUES_PROBE_BYTES = 64 * 1024;
    var MAX_CUES_BYTES = 8 * 1024 * 1024;
    var MAX_CLUSTER_BYTES = 20 * 1024 * 1024;
    var MAX_WINDOW_BYTES = 3 * 1024 * 1024;
    var MAX_BLOCK_BYTES = 1024 * 1024;
    var MAX_CUED_FRAME_CACHE_BYTES = 2 * 1024 * 1024;
    var CUED_BLOCK_PROBE_BYTES = 64 * 1024;
    var MAX_CUED_BLOCK_ELEMENT_BYTES = MAX_BLOCK_BYTES + 64 * 1024;
    var MIN_CLUSTER_HEADER_BYTES = 5;
    var MAX_CLUSTER_HEADER_BYTES = 12;
    var MAX_REDIRECTS = 4;
    var REQUEST_TIMEOUT_MS = 15e3;
    var MIN_ADDRESS_ATTEMPT_TIMEOUT_MS = 2500;
    var METADATA_CACHE_TTL_MS = 10 * 60 * 1e3;
    var WINDOW_CACHE_TTL_MS = 5 * 60 * 1e3;
    var MAX_METADATA_CACHE_ENTRIES = 6;
    var MAX_WINDOW_CACHE_ENTRIES = 12;
    var MAX_CUED_FRAME_CACHE_ENTRIES = 512;
    var CUED_FRAME_CACHE_TTL_MS = 5 * 60 * 1e3;
    var WINDOW_BUCKET_SECONDS = 90;
    var WINDOW_END_QUANTUM_SECONDS = 30;
    var MIN_WINDOW_SECONDS = 120;
    var MAX_WINDOW_SECONDS = 270;
    var MAX_TEXT_SUBTITLE_WINDOW_BYTES = 512 * 1024;
    var MAX_TEXT_ASS_BODY_BYTES = 512 * 1024;
    var MAX_TEXT_CODEC_PRIVATE_BYTES = 256 * 1024;
    var DEFAULT_TEXT_CUE_DURATION_MS = 5e3;
    var MAX_TEXT_CUE_DURATION_MS = 3e4;
    var MAX_CONCURRENT_CLUSTER_REQUESTS = 3;
    var MAX_CONCURRENT_CUED_BLOCK_REQUESTS = 6;
    var MAX_TEXT_SUBTITLE_TIMELINE_CUES = 12e3;
    var PGS_SYNC_SCAN_BATCH_CUES = 8;
    var PGS_MAX_SYNC_SCAN_CUES = 96;
    var PGS_MAX_SYNC_LOOKBACK_MS = 15 * 60 * 1e3;
    var BITMAP_SUBTITLE_FORMAT_BY_CODEC_ID = {
      S_VOBSUB: "vobsub",
      "S_HDMV/PGS": "pgs"
    };
    var ID_SEGMENT = 408125543;
    var ID_SEEK_HEAD = 290298740;
    var ID_SEEK = 19899;
    var ID_SEEK_ID = 21419;
    var ID_SEEK_POSITION = 21420;
    var ID_INFO = 357149030;
    var ID_TIMECODE_SCALE = 2807729;
    var ID_TRACKS = 374648427;
    var ID_TRACK_ENTRY = 174;
    var ID_TRACK_NUMBER = 215;
    var ID_TRACK_TYPE = 131;
    var ID_CODEC_ID = 134;
    var ID_CODEC_PRIVATE = 25506;
    var ID_LANGUAGE = 2274716;
    var ID_LANGUAGE_IETF = 2274717;
    var ID_NAME = 21358;
    var ID_CONTENT_ENCODINGS = 28032;
    var ID_CONTENT_ENCODING = 25152;
    var ID_CONTENT_COMPRESSION = 20532;
    var ID_CONTENT_COMP_ALGO = 16980;
    var ID_CONTENT_COMP_SETTINGS = 16981;
    var ID_CUES = 475249515;
    var ID_CUE_POINT = 187;
    var ID_CUE_TIME = 179;
    var ID_CUE_TRACK_POSITIONS = 183;
    var ID_CUE_TRACK = 247;
    var ID_CUE_CLUSTER_POSITION = 241;
    var ID_CUE_RELATIVE_POSITION = 240;
    var ID_CUE_DURATION = 178;
    var ID_CLUSTER = 524531317;
    var ID_CLUSTER_TIMECODE = 231;
    var ID_SIMPLE_BLOCK = 163;
    var ID_BLOCK_GROUP = 160;
    var ID_BLOCK = 161;
    var ID_BLOCK_DURATION = 155;
    var PGS_SEGMENT_PRESENTATION_COMPOSITION = 22;
    var PGS_COMPOSITION_STATE_EPOCH_START = 128;
    var PGS_COMPOSITION_STATE_ACQUISITION_POINT = 64;
    var PGS_TIMESTAMP_WRAP = 4294967296;
    var MPEG_PACK_HEADER = Buffer.from([
      0,
      0,
      1,
      186,
      68,
      0,
      4,
      0,
      4,
      1,
      0,
      0,
      3,
      248
    ]);
    var metadataCache = /* @__PURE__ */ new Map();
    var metadataRequests = /* @__PURE__ */ new Map();
    var windowCache = /* @__PURE__ */ new Map();
    var windowRequests = /* @__PURE__ */ new Map();
    var textWindowCache = /* @__PURE__ */ new Map();
    var textWindowRequests = /* @__PURE__ */ new Map();
    var cuedFrameCache = /* @__PURE__ */ new Map();
    var cuedFrameCacheBytes = 0;
    var clusterRangeRequests = /* @__PURE__ */ new Map();
    var activePgsWindowRequests = /* @__PURE__ */ new Map();
    var activeTextWindowRequests = /* @__PURE__ */ new Map();
    function bitmapSubtitleError(code, message, details) {
      var error = new Error(message);
      error.code = code;
      error.details = details || null;
      return error;
    }
    function normalizeMediaUrl(value) {
      var text = String(value || "").trim();
      var parsed;
      try {
        parsed = parseUrl2(text);
      } catch (_) {
        throw bitmapSubtitleError("INVALID_URL", "Bitmap subtitle source URL is invalid");
      }
      if (parsed.protocol !== "http:" && parsed.protocol !== "https:") {
        throw bitmapSubtitleError("INVALID_URL", "Bitmap subtitle source must use HTTP or HTTPS");
      }
      return parsed.href;
    }
    function trimCache(cache, maxEntries) {
      while (cache.size > maxEntries) {
        cache.delete(cache.keys().next().value);
      }
    }
    function getCached(cache, key) {
      var entry = cache.get(key);
      if (!entry) return null;
      if (entry.expiresAt <= Date.now()) {
        cache.delete(key);
        return null;
      }
      cache.delete(key);
      cache.set(key, entry);
      return entry.value;
    }
    function setCached(cache, key, value, ttlMs, maxEntries) {
      cache.delete(key);
      cache.set(key, { value, expiresAt: Date.now() + ttlMs });
      trimCache(cache, maxEntries);
    }
    function getCachedCuedFrame(key) {
      var entry = cuedFrameCache.get(key);
      if (!entry) return null;
      if (entry.expiresAt <= Date.now()) {
        cuedFrameCache.delete(key);
        cuedFrameCacheBytes -= entry.bytes;
        return null;
      }
      cuedFrameCache.delete(key);
      cuedFrameCache.set(key, entry);
      return entry.value;
    }
    function setCachedCuedFrame(key, frame) {
      var payloadBytes = Number(frame && frame.payload && frame.payload.length) || 0;
      if (payloadBytes > MAX_CUED_FRAME_CACHE_BYTES) return;
      var previous = cuedFrameCache.get(key);
      if (previous) {
        cuedFrameCacheBytes -= previous.bytes;
        cuedFrameCache.delete(key);
      }
      cuedFrameCache.set(key, {
        value: frame,
        expiresAt: Date.now() + CUED_FRAME_CACHE_TTL_MS,
        bytes: payloadBytes
      });
      cuedFrameCacheBytes += payloadBytes;
      while (cuedFrameCache.size > MAX_CUED_FRAME_CACHE_ENTRIES || cuedFrameCacheBytes > MAX_CUED_FRAME_CACHE_BYTES) {
        var oldestKey = cuedFrameCache.keys().next().value;
        var oldest = cuedFrameCache.get(oldestKey);
        cuedFrameCache.delete(oldestKey);
        cuedFrameCacheBytes -= oldest ? oldest.bytes : 0;
      }
    }
    function cuedFrameCacheKey(mediaUrl, track, cue) {
      return mediaUrl + "::" + String(track && track.number) + "::" + String(cue && cue.clusterPosition) + "::" + String(cue && cue.relativePosition) + "::" + String(cue && cue.timeTicks) + "::" + String(cue && cue.timeMs) + "::" + String(cue && cue.durationTicks);
    }
    function destroyClientRequest(req, error) {
      if (!req) return;
      if (typeof req.abort === "function") {
        try {
          req.abort();
          return;
        } catch (_) {
        }
      }
      if (typeof req.destroy === "function") {
        try {
          req.destroy(error);
        } catch (_) {
        }
      }
    }
    function requestRange(url, start, end, maxBytes, redirects, requestContext2) {
      var redirectCount = Number(redirects || 0);
      return new Promise(function(resolve, reject) {
        var settled = false;
        function finishResolve(value) {
          if (settled) return;
          settled = true;
          resolve(value);
        }
        function finishReject(error) {
          if (settled) return;
          settled = true;
          reject(error);
        }
        if (requestContext2 && requestContext2.cancelled) {
          finishReject(
            bitmapSubtitleError("REQUEST_SUPERSEDED", "Bitmap subtitle request was superseded")
          );
          return;
        }
        var parsed;
        try {
          parsed = parseUrl2(url);
        } catch (_) {
          finishReject(bitmapSubtitleError("INVALID_URL", "Invalid bitmap subtitle range URL"));
          return;
        }
        var transport = parsed.protocol === "https:" ? https : http;
        var requestOptions = {
          protocol: parsed.protocol,
          hostname: String(parsed.hostname || "").replace(/^\[|\]$/g, ""),
          port: parsed.port || void 0,
          path: (parsed.pathname || "/") + (parsed.search || ""),
          method: "GET",
          headers: {
            Range: "bytes=" + start + "-" + end,
            "Accept-Encoding": "identity",
            "User-Agent": "NuvioTV/bitmap-subtitles"
          }
        };
        if (parsed.auth) {
          requestOptions.auth = parsed.auth;
        } else if (parsed.username || parsed.password) {
          requestOptions.auth = decodeURIComponent(parsed.username || "") + ":" + decodeURIComponent(parsed.password || "");
        }
        if (parsed.protocol === "https:") {
          var trustedCa = legacyTrustedCa();
          if (trustedCa) requestOptions.ca = trustedCa;
        }
        if (typeof net.getDefaultAutoSelectFamilyAttemptTimeout === "function") {
          requestOptions.autoSelectFamilyAttemptTimeout = Math.max(
            MIN_ADDRESS_ATTEMPT_TIMEOUT_MS,
            net.getDefaultAutoSelectFamilyAttemptTimeout()
          );
        }
        var req = transport.request(requestOptions, function(res) {
          var statusCode = Number(res.statusCode || 0);
          if (statusCode >= 300 && statusCode < 400 && res.headers.location) {
            res.resume();
            if (requestContext2) requestContext2.requests.delete(req);
            if (redirectCount >= MAX_REDIRECTS) {
              finishReject(
                bitmapSubtitleError(
                  "TOO_MANY_REDIRECTS",
                  "Bitmap subtitle source redirected too many times"
                )
              );
              return;
            }
            var redirected;
            try {
              redirected = parseUrl2(res.headers.location, parsed).href;
            } catch (_) {
              finishReject(bitmapSubtitleError("INVALID_URL", "Invalid bitmap subtitle redirect URL"));
              return;
            }
            requestRange(redirected, start, end, maxBytes, redirectCount + 1, requestContext2).then(
              finishResolve,
              finishReject
            );
            return;
          }
          if (statusCode !== 206 && !(statusCode === 200 && start === 0)) {
            res.resume();
            if (requestContext2) requestContext2.requests.delete(req);
            finishReject(
              bitmapSubtitleError(
                "RANGE_UNAVAILABLE",
                "Bitmap subtitle source did not honor HTTP Range",
                { statusCode }
              )
            );
            return;
          }
          var chunks = [];
          var received = 0;
          res.on("data", function(chunk) {
            if (settled) return;
            received += chunk.length;
            if (received > maxBytes) {
              var sizeError = bitmapSubtitleError(
                "RANGE_TOO_LARGE",
                "Bitmap subtitle range exceeded its safety limit"
              );
              if (requestContext2) requestContext2.requests.delete(req);
              destroyClientRequest(req, sizeError);
              finishReject(sizeError);
              return;
            }
            chunks.push(chunk);
          });
          res.once("aborted", function() {
            if (requestContext2) requestContext2.requests.delete(req);
            finishReject(
              bitmapSubtitleError("RANGE_ABORTED", "Bitmap subtitle range response aborted")
            );
          });
          res.on("error", function() {
            if (requestContext2) requestContext2.requests.delete(req);
            finishReject(
              bitmapSubtitleError("RANGE_ABORTED", "Bitmap subtitle range response aborted")
            );
          });
          res.on("end", function() {
            var totalSize = null;
            var contentRange = String(res.headers["content-range"] || "");
            var rangeMatch = contentRange.match(/bytes\s+\d+-\d+\/(\d+|\*)/i);
            if (rangeMatch && rangeMatch[1] !== "*") {
              totalSize = Number(rangeMatch[1]);
            } else if (statusCode === 200) {
              totalSize = Number(res.headers["content-length"] || 0) || null;
            }
            if (requestContext2) requestContext2.requests.delete(req);
            finishResolve({
              buffer: Buffer.concat(chunks),
              totalSize,
              finalUrl: parsed.href,
              statusCode
            });
          });
        });
        if (requestContext2) requestContext2.requests.add(req);
        req.setTimeout(REQUEST_TIMEOUT_MS, function() {
          var timeoutError = bitmapSubtitleError(
            "RANGE_TIMEOUT",
            "Bitmap subtitle range request timed out"
          );
          if (requestContext2) requestContext2.requests.delete(req);
          destroyClientRequest(req, timeoutError);
          finishReject(timeoutError);
        });
        req.on("error", function(error) {
          if (requestContext2) requestContext2.requests.delete(req);
          finishReject(error);
        });
        req.end();
      });
    }
    function vintWidth(firstByte) {
      if (!firstByte) return 0;
      for (var width = 1; width <= 8; width += 1) {
        if (firstByte & 1 << 8 - width) return width;
      }
      return 0;
    }
    function readElementId(data, offset) {
      var first = data[offset];
      var width = vintWidth(first);
      if (!width || width > 4 || offset + width > data.length) return null;
      var value = first;
      for (var index = 1; index < width; index += 1) {
        value = value * 256 + data[offset + index];
      }
      return { value: value >>> 0, width };
    }
    function readVint(data, offset) {
      var first = data[offset];
      var width = vintWidth(first);
      if (!width || offset + width > data.length) return null;
      var marker = 1 << 8 - width;
      var value = first & marker - 1;
      for (var index = 1; index < width; index += 1) {
        value = value * 256 + data[offset + index];
      }
      return { value, width };
    }
    function readElement(data, offset, limit, allowTruncated) {
      var id = readElementId(data, offset);
      if (!id) return null;
      var size = readVint(data, offset + id.width);
      if (!size) return null;
      var unknown = size.value === Math.pow(2, size.width * 7) - 1;
      var dataStart = offset + id.width + size.width;
      var dataEnd = unknown ? limit : dataStart + size.value;
      if (dataStart > limit || !allowTruncated && dataEnd > limit) return null;
      return {
        id: id.value,
        start: offset,
        dataStart,
        dataEnd: Math.min(dataEnd, limit),
        declaredDataEnd: dataEnd,
        totalSize: unknown ? null : dataEnd - offset,
        truncated: dataEnd > limit,
        unknownSize: unknown
      };
    }
    function childElements(data, start, end) {
      var items = [];
      var offset = start;
      while (offset < end) {
        var element = readElement(data, offset, end, false);
        if (!element || element.declaredDataEnd <= offset) break;
        items.push(element);
        offset = element.declaredDataEnd;
      }
      return items;
    }
    function findChild(data, parent, id) {
      var children = childElements(data, parent.dataStart, parent.dataEnd);
      for (var index = 0; index < children.length; index += 1) {
        if (children[index].id === id) return children[index];
      }
      return null;
    }
    function readUnsigned(data, element) {
      if (!element) return null;
      var size = element.dataEnd - element.dataStart;
      if (size <= 0 || size > 8) return null;
      var value = 0;
      for (var index = element.dataStart; index < element.dataEnd; index += 1) {
        value = value * 256 + data[index];
      }
      return value;
    }
    function readString(data, element) {
      if (!element) return "";
      return data.slice(element.dataStart, element.dataEnd).toString("utf8").replace(/\0+$/g, "").trim();
    }
    function readBinaryId(data, element) {
      if (!element) return null;
      var value = 0;
      for (var index = element.dataStart; index < element.dataEnd; index += 1) {
        value = value * 256 + data[index];
      }
      return value >>> 0;
    }
    function parseCompression(data, trackEntry) {
      var encodings = findChild(data, trackEntry, ID_CONTENT_ENCODINGS);
      if (!encodings) return { type: "none", settings: Buffer.alloc(0) };
      var encoding = findChild(data, encodings, ID_CONTENT_ENCODING);
      var compression = encoding ? findChild(data, encoding, ID_CONTENT_COMPRESSION) : null;
      if (!compression) return { type: "none", settings: Buffer.alloc(0) };
      var algo = readUnsigned(data, findChild(data, compression, ID_CONTENT_COMP_ALGO));
      var settingsElement = findChild(data, compression, ID_CONTENT_COMP_SETTINGS);
      var settings = settingsElement ? Buffer.from(data.slice(settingsElement.dataStart, settingsElement.dataEnd)) : Buffer.alloc(0);
      if (algo == null || algo === 0) return { type: "zlib", settings };
      if (algo === 3) return { type: "header", settings };
      return { type: "unsupported", algorithm: algo, settings };
    }
    function parseTracks(data, tracksElement) {
      return childElements(data, tracksElement.dataStart, tracksElement.dataEnd).filter(function(entry) {
        return entry.id === ID_TRACK_ENTRY;
      }).map(function(entry) {
        var codecPrivate = findChild(data, entry, ID_CODEC_PRIVATE);
        return {
          number: readUnsigned(data, findChild(data, entry, ID_TRACK_NUMBER)),
          type: readUnsigned(data, findChild(data, entry, ID_TRACK_TYPE)),
          codecId: readString(data, findChild(data, entry, ID_CODEC_ID)),
          language: readString(data, findChild(data, entry, ID_LANGUAGE_IETF)) || readString(data, findChild(data, entry, ID_LANGUAGE)),
          name: readString(data, findChild(data, entry, ID_NAME)),
          codecPrivate: codecPrivate ? Buffer.from(data.slice(codecPrivate.dataStart, codecPrivate.dataEnd)) : Buffer.alloc(0),
          compression: parseCompression(data, entry)
        };
      });
    }
    function parseHeader(data, totalSize) {
      var offset = 0;
      var segment = null;
      while (offset < data.length) {
        var top = readElement(data, offset, data.length, true);
        if (!top) break;
        if (top.id === ID_SEGMENT) {
          segment = top;
          break;
        }
        if (top.truncated) break;
        offset = top.declaredDataEnd;
      }
      if (!segment) throw bitmapSubtitleError("INVALID_MATROSKA", "Matroska Segment was not found");
      var seekPositions = {};
      var timecodeScaleNs = 1e6;
      var tracks = [];
      var childOffset = segment.dataStart;
      while (childOffset < data.length) {
        var child = readElement(data, childOffset, data.length, true);
        if (!child || child.truncated) break;
        if (child.id === ID_SEEK_HEAD) {
          childElements(data, child.dataStart, child.dataEnd).forEach(function(seek) {
            if (seek.id !== ID_SEEK) return;
            var targetId = readBinaryId(data, findChild(data, seek, ID_SEEK_ID));
            var position = readUnsigned(data, findChild(data, seek, ID_SEEK_POSITION));
            if (targetId != null && position != null) seekPositions[targetId] = position;
          });
        } else if (child.id === ID_INFO) {
          var scale = readUnsigned(data, findChild(data, child, ID_TIMECODE_SCALE));
          if (scale) timecodeScaleNs = scale;
        } else if (child.id === ID_TRACKS) {
          tracks = parseTracks(data, child);
        }
        childOffset = child.declaredDataEnd;
      }
      if (!tracks.length)
        throw bitmapSubtitleError(
          "TRACKS_NOT_FOUND",
          "Matroska tracks were not found in the header probe"
        );
      if (seekPositions[ID_CUES] == null)
        throw bitmapSubtitleError("CUES_NOT_FOUND", "Matroska SeekHead does not reference Cues");
      return {
        totalSize,
        segmentDataStart: segment.dataStart,
        segmentDataEnd: segment.totalSize == null ? totalSize : Math.min(totalSize, segment.declaredDataEnd),
        cuesOffset: segment.dataStart + seekPositions[ID_CUES],
        timecodeScaleNs,
        tracks
      };
    }
    function parseCues(data, timecodeScaleNs) {
      var cuesElement = readElement(data, 0, data.length, false);
      if (!cuesElement || cuesElement.id !== ID_CUES) {
        throw bitmapSubtitleError("INVALID_CUES", "Matroska Cues element is invalid or truncated");
      }
      var cues2 = [];
      childElements(data, cuesElement.dataStart, cuesElement.dataEnd).forEach(function(point) {
        if (point.id !== ID_CUE_POINT) return;
        var cueTicks = readUnsigned(data, findChild(data, point, ID_CUE_TIME));
        if (cueTicks == null) return;
        var timeMs = cueTicks * timecodeScaleNs / 1e6;
        childElements(data, point.dataStart, point.dataEnd).forEach(function(position) {
          if (position.id !== ID_CUE_TRACK_POSITIONS) return;
          var track = readUnsigned(data, findChild(data, position, ID_CUE_TRACK));
          var clusterPosition = readUnsigned(data, findChild(data, position, ID_CUE_CLUSTER_POSITION));
          var relativePosition = readUnsigned(
            data,
            findChild(data, position, ID_CUE_RELATIVE_POSITION)
          );
          var durationTicks = readUnsigned(data, findChild(data, position, ID_CUE_DURATION));
          if (track == null || clusterPosition == null) return;
          cues2.push({
            timeMs,
            timeTicks: cueTicks,
            track,
            clusterPosition,
            relativePosition,
            durationTicks
          });
        });
      });
      cues2.sort(function(left, right) {
        return left.timeMs - right.timeMs || left.clusterPosition - right.clusterPosition || Number(left.relativePosition || 0) - Number(right.relativePosition || 0) || left.track - right.track;
      });
      if (!cues2.length)
        throw bitmapSubtitleError("EMPTY_CUES", "Matroska Cues did not contain usable positions");
      return cues2;
    }
    function loadMetadata(mediaUrl) {
      return __async(this, null, function* () {
        var cached = getCached(metadataCache, mediaUrl);
        if (cached) return cached;
        if (metadataRequests.has(mediaUrl)) return metadataRequests.get(mediaUrl);
        var request = (function() {
          return __async(this, null, function* () {
            var head = yield requestRange(mediaUrl, 0, HEADER_PROBE_BYTES - 1, HEADER_PROBE_BYTES);
            if (!head.totalSize)
              throw bitmapSubtitleError("SIZE_UNKNOWN", "Bitmap subtitle source size is unknown");
            var metadata = parseHeader(head.buffer, head.totalSize);
            var cuesProbeEnd = Math.min(metadata.totalSize - 1, metadata.cuesOffset + CUES_PROBE_BYTES - 1);
            var cuesProbe = yield requestRange(
              mediaUrl,
              metadata.cuesOffset,
              cuesProbeEnd,
              CUES_PROBE_BYTES
            );
            var cuesHeader = readElement(cuesProbe.buffer, 0, cuesProbe.buffer.length, true);
            if (!cuesHeader || cuesHeader.id !== ID_CUES || cuesHeader.totalSize == null) {
              throw bitmapSubtitleError("INVALID_CUES", "Matroska Cues size could not be determined");
            }
            if (cuesHeader.totalSize > MAX_CUES_BYTES) {
              throw bitmapSubtitleError(
                "CUES_TOO_LARGE",
                "Matroska Cues exceed the supported safety limit"
              );
            }
            var cuesBuffer = cuesProbe.buffer;
            if (cuesBuffer.length < cuesHeader.totalSize) {
              cuesBuffer = (yield requestRange(
                mediaUrl,
                metadata.cuesOffset,
                metadata.cuesOffset + cuesHeader.totalSize - 1,
                MAX_CUES_BYTES
              )).buffer;
            }
            metadata.cues = parseCues(cuesBuffer, metadata.timecodeScaleNs);
            metadata.clusterPositions = Array.from(
              new Set(
                metadata.cues.map(function(cue) {
                  return cue.clusterPosition;
                })
              )
            ).sort(function(a, b) {
              return a - b;
            });
            setCached(metadataCache, mediaUrl, metadata, METADATA_CACHE_TTL_MS, MAX_METADATA_CACHE_ENTRIES);
            return metadata;
          });
        })();
        metadataRequests.set(mediaUrl, request);
        try {
          return yield request;
        } finally {
          metadataRequests.delete(mediaUrl);
        }
      });
    }
    function decodeBlockPayload(payload, compression) {
      if (!compression || compression.type === "none") return payload;
      if (compression.type === "header") return Buffer.concat([compression.settings, payload]);
      if (compression.type === "zlib") {
        var inflated = zlib.inflateSync(payload, { maxOutputLength: MAX_BLOCK_BYTES });
        if (inflated.length > MAX_BLOCK_BYTES) {
          throw bitmapSubtitleError(
            "BLOCK_TOO_LARGE",
            "Inflated bitmap subtitle block exceeded its safety limit"
          );
        }
        return inflated;
      }
      throw bitmapSubtitleError(
        "UNSUPPORTED_COMPRESSION",
        "Unsupported Matroska subtitle compression",
        {
          algorithm: compression.algorithm
        }
      );
    }
    function getBitmapSubtitleFormat(track) {
      return BITMAP_SUBTITLE_FORMAT_BY_CODEC_ID[String(track && track.codecId || "")] || null;
    }
    function isBitmapSubtitleTrack(track) {
      return Boolean(track && track.type === 17 && getBitmapSubtitleFormat(track));
    }
    function validateVobSubPayload(payload) {
      if (!payload || payload.length < 4) return false;
      var packetSize = payload.readUInt16BE(0);
      var controlOffset = payload.readUInt16BE(2);
      return packetSize === payload.length && controlOffset >= 4 && controlOffset <= packetSize;
    }
    function parseBlock(data, element, track, clusterTicks, timecodeScaleNs, blockOrder, blockDurationTicks) {
      var raw = data.slice(element.dataStart, element.dataEnd);
      var trackVint = readVint(raw, 0);
      if (!trackVint || trackVint.value !== track.number || raw.length < trackVint.width + 3)
        return null;
      var relativeTicks = raw.readInt16BE(trackVint.width);
      var flags = raw[trackVint.width + 2];
      if ((flags & 6) !== 0) {
        throw bitmapSubtitleError(
          "LACED_BITMAP_SUBTITLE",
          "Laced Matroska bitmap subtitle blocks are not supported"
        );
      }
      var payload = decodeBlockPayload(raw.slice(trackVint.width + 3), track.compression);
      if (payload.length > MAX_BLOCK_BYTES) {
        throw bitmapSubtitleError("BLOCK_TOO_LARGE", "Bitmap subtitle block exceeded its safety limit");
      }
      var absoluteTicks = clusterTicks + relativeTicks;
      if (absoluteTicks < 0) return null;
      var timestampNs = absoluteTicks * timecodeScaleNs;
      var durationTicks = Number(blockDurationTicks || 0);
      return {
        timestampMs: timestampNs / 1e6,
        timestampNs,
        durationMs: Number.isFinite(durationTicks) && durationTicks > 0 ? durationTicks * timecodeScaleNs / 1e6 : 0,
        payload,
        blockOrder: Number(blockOrder || 0)
      };
    }
    function parseCluster(data, track, timecodeScaleNs) {
      var cluster = readElement(data, 0, data.length, false);
      if (!cluster || cluster.id !== ID_CLUSTER) {
        throw bitmapSubtitleError("INVALID_CLUSTER", "Matroska cluster range is invalid or truncated");
      }
      var children = childElements(data, cluster.dataStart, cluster.dataEnd);
      var clusterTicks = 0;
      for (var index = 0; index < children.length; index += 1) {
        if (children[index].id === ID_CLUSTER_TIMECODE) {
          clusterTicks = readUnsigned(data, children[index]) || 0;
          break;
        }
      }
      var frames = [];
      children.forEach(function(child, childIndex) {
        var block = null;
        var blockDurationTicks = 0;
        if (child.id === ID_SIMPLE_BLOCK) {
          block = child;
        } else if (child.id === ID_BLOCK_GROUP) {
          block = findChild(data, child, ID_BLOCK);
          blockDurationTicks = readUnsigned(data, findChild(data, child, ID_BLOCK_DURATION)) || 0;
        }
        if (!block) return;
        var frame = parseBlock(
          data,
          block,
          track,
          clusterTicks,
          timecodeScaleNs,
          childIndex,
          blockDurationTicks
        );
        if (frame) frames.push(frame);
      });
      return frames;
    }
    function nextClusterPosition(metadata, clusterPosition) {
      for (var index = 0; index < metadata.clusterPositions.length; index += 1) {
        if (metadata.clusterPositions[index] > clusterPosition) return metadata.clusterPositions[index];
      }
      return metadata.segmentDataEnd - metadata.segmentDataStart;
    }
    function selectClusterPositions(metadata, trackNumber, startMs, endMs) {
      var trackCues = metadata.cues.filter(function(cue) {
        return cue.track === trackNumber;
      });
      var selected = trackCues.filter(function(cue) {
        return cue.timeMs >= startMs && cue.timeMs <= endMs;
      });
      var previous = null;
      trackCues.forEach(function(cue) {
        if (cue.timeMs < startMs && (!previous || cue.timeMs > previous.timeMs)) previous = cue;
      });
      if (previous && startMs - previous.timeMs <= 3e4) selected.unshift(previous);
      if (!selected.length) return [];
      return Array.from(
        new Set(
          selected.map(function(cue) {
            return cue.clusterPosition;
          })
        )
      ).sort(function(a, b) {
        return a - b;
      });
    }
    function getTrackCues(metadata, trackNumber) {
      var seenPositions = /* @__PURE__ */ new Set();
      return metadata.cues.filter(function(cue) {
        var key = cue.relativePosition == null ? String(cue.clusterPosition) : cue.clusterPosition + ":" + cue.relativePosition;
        if (cue.track !== trackNumber || seenPositions.has(key)) return false;
        seenPositions.add(key);
        return true;
      });
    }
    function selectTextSubtitleCues(metadata, trackNumber, startMs, endMs) {
      var trackCues = getTrackCues(metadata, trackNumber);
      var selected = trackCues.filter(function(cue) {
        return cue.timeMs >= startMs && cue.timeMs <= endMs;
      });
      var previous = null;
      trackCues.forEach(function(cue) {
        if (cue.timeMs < startMs && (!previous || cue.timeMs > previous.timeMs)) previous = cue;
      });
      if (previous && startMs - previous.timeMs <= 3e4) selected.unshift(previous);
      return selected;
    }
    function selectTimelineTextTrack(metadata, trackNumber, trackOrdinal) {
      var requested = findTextSubtitleTrack(metadata, trackNumber, trackOrdinal);
      if (requested) return requested;
      var hasSelector = Number.isFinite(Math.trunc(Number(trackNumber))) && Math.trunc(Number(trackNumber)) > 0 || Number.isFinite(Math.trunc(Number(trackOrdinal))) && Math.trunc(Number(trackOrdinal)) >= 0;
      if (hasSelector) return null;
      var best = null;
      var bestScore = -1;
      metadata.tracks.filter(isTextSubtitleTrack).forEach(function(track) {
        var cues2 = getTrackCues(metadata, track.number);
        if (cues2.length < 8) return;
        var span = cues2[cues2.length - 1].timeMs - cues2[0].timeMs;
        if (span < 45e3) return;
        var score = cues2.length + Math.min(span / 6e4, 60);
        if (score > bestScore) {
          best = track;
          bestScore = score;
        }
      });
      return best;
    }
    function buildTextSubtitleTimelinePayload(metadata, track) {
      var timecodeScaleMs = Number(metadata.timecodeScaleNs || 1e6) / 1e6;
      var cues2 = getTrackCues(metadata, track.number).map(function(cue) {
        var startMs = Math.max(0, Math.round(Number(cue.timeMs) || 0));
        var durationTicks = Number(cue.durationTicks);
        return {
          startMs,
          durationMs: Number.isFinite(durationTicks) && durationTicks > 0 ? Math.max(1, Math.round(durationTicks * timecodeScaleMs)) : null
        };
      }).filter(function(cue) {
        return Number.isFinite(cue.startMs);
      }).sort(function(left, right) {
        return left.startMs - right.startMs;
      });
      if (cues2.length > MAX_TEXT_SUBTITLE_TIMELINE_CUES) {
        throw bitmapSubtitleError(
          "TIMELINE_TOO_LARGE",
          "Embedded subtitle timeline exceeds the supported safety limit"
        );
      }
      return {
        format: "timeline",
        trackNumber: track.number,
        codecId: track.codecId || "",
        language: track.language || "",
        name: track.name || "",
        cueCount: cues2.length,
        windowStartSeconds: cues2.length ? cues2[0].startMs / 1e3 : 0,
        windowEndSeconds: cues2.length ? cues2[cues2.length - 1].startMs / 1e3 : 0,
        cues: cues2
      };
    }
    function cuePositionKey(cue) {
      return cue.clusterPosition + ":" + cue.relativePosition;
    }
    function buildClusterRanges(metadata, positions) {
      return positions.map(function(clusterPosition) {
        var nextPosition = nextClusterPosition(metadata, clusterPosition);
        var clusterSize = nextPosition - clusterPosition;
        if (clusterSize <= 0 || clusterSize > MAX_CLUSTER_BYTES) {
          throw bitmapSubtitleError(
            "CLUSTER_TOO_LARGE",
            "Matroska subtitle cluster exceeded its safety limit",
            { clusterSize }
          );
        }
        return {
          clusterPosition,
          absoluteStart: metadata.segmentDataStart + clusterPosition,
          clusterSize
        };
      });
    }
    function loadClusterFrames(mediaUrl, metadata, track, positions, requestContext2) {
      return __async(this, null, function* () {
        var clusterRanges = buildClusterRanges(
          metadata,
          Array.from(new Set(positions)).sort(function(left, right) {
            return left - right;
          })
        );
        var clusterFrames = yield mapWithConcurrency(
          clusterRanges,
          MAX_CONCURRENT_CLUSTER_REQUESTS,
          function(range) {
            return __async(this, null, function* () {
              var response = yield requestClusterRange(
                mediaUrl,
                range.absoluteStart,
                range.clusterSize,
                requestContext2
              );
              return parseCluster(response.buffer, track, metadata.timecodeScaleNs).map(function(frame) {
                return Object.assign(frame, { clusterPosition: range.clusterPosition });
              });
            });
          }
        );
        var frames = [];
        clusterFrames.forEach(function(entries) {
          frames.push.apply(frames, entries);
        });
        frames.sort(compareFrames);
        return frames;
      });
    }
    function invalidCuePosition(message, details) {
      return bitmapSubtitleError("INVALID_CUE_POSITION", message, details);
    }
    function getCuedBlockTrackNumber(data, element) {
      var block = element;
      if (element.id === ID_BLOCK_GROUP) {
        var childOffset = element.dataStart;
        block = null;
        while (childOffset < element.dataEnd) {
          var child = readElement(data, childOffset, element.dataEnd, true);
          if (!child) break;
          if (child.id === ID_BLOCK) {
            block = child;
            break;
          }
          if (child.truncated || child.declaredDataEnd <= childOffset) break;
          childOffset = child.declaredDataEnd;
        }
        if (!block) return null;
      }
      var trackVint = readVint(data, block.dataStart);
      return trackVint ? trackVint.value : null;
    }
    function findCuedBlockElement(data, track) {
      for (var offset = MIN_CLUSTER_HEADER_BYTES; offset <= MAX_CLUSTER_HEADER_BYTES && offset < data.length; offset += 1) {
        var element = readElement(data, offset, data.length, true);
        if (element && (element.id === ID_SIMPLE_BLOCK || element.id === ID_BLOCK_GROUP) && element.totalSize != null && getCuedBlockTrackNumber(data, element) === track.number) {
          return element;
        }
      }
      return null;
    }
    function parseCuedBlock(data, element, track, cue, timecodeScaleNs) {
      var block = null;
      var blockDurationTicks = 0;
      if (element.id === ID_SIMPLE_BLOCK) {
        block = element;
      } else if (element.id === ID_BLOCK_GROUP) {
        block = findChild(data, element, ID_BLOCK);
        blockDurationTicks = readUnsigned(data, findChild(data, element, ID_BLOCK_DURATION)) || 0;
      }
      if (!block) {
        throw invalidCuePosition("CueRelativePosition did not reference a subtitle block", {
          clusterPosition: cue.clusterPosition,
          relativePosition: cue.relativePosition
        });
      }
      var raw = data.slice(block.dataStart, block.dataEnd);
      var trackVint = readVint(raw, 0);
      if (!trackVint || trackVint.value !== track.number || raw.length < trackVint.width + 3) {
        throw invalidCuePosition("CueRelativePosition referenced a different Matroska track", {
          clusterPosition: cue.clusterPosition,
          relativePosition: cue.relativePosition
        });
      }
      var flags = raw[trackVint.width + 2];
      if ((flags & 6) !== 0) {
        throw bitmapSubtitleError(
          "LACED_BITMAP_SUBTITLE",
          "Laced Matroska bitmap subtitle blocks are not supported"
        );
      }
      var payload = decodeBlockPayload(raw.slice(trackVint.width + 3), track.compression);
      if (payload.length > MAX_BLOCK_BYTES) {
        throw bitmapSubtitleError("BLOCK_TOO_LARGE", "Bitmap subtitle block exceeded its safety limit");
      }
      var timestampNs = cue.timeTicks * timecodeScaleNs;
      var durationTicks = blockDurationTicks || Number(cue.durationTicks || 0);
      return {
        timestampMs: cue.timeMs,
        timestampNs,
        durationMs: Number.isFinite(durationTicks) && durationTicks > 0 ? durationTicks * timecodeScaleNs / 1e6 : 0,
        payload,
        blockOrder: cue.relativePosition,
        clusterPosition: cue.clusterPosition
      };
    }
    function loadCuedBlockFrame(mediaUrl, metadata, track, cue, requestContext2) {
      return __async(this, null, function* () {
        if (cue.relativePosition == null || cue.relativePosition < 0) {
          throw invalidCuePosition("Cue has no usable CueRelativePosition", {
            clusterPosition: cue.clusterPosition
          });
        }
        var clusterEnd = metadata.segmentDataStart + nextClusterPosition(metadata, cue.clusterPosition);
        var probeStart = metadata.segmentDataStart + cue.clusterPosition + cue.relativePosition;
        var availableBytes = clusterEnd - probeStart;
        if (availableBytes <= 0) {
          throw invalidCuePosition("CueRelativePosition points outside its Cluster", {
            clusterPosition: cue.clusterPosition,
            relativePosition: cue.relativePosition
          });
        }
        var probeBytes = Math.min(CUED_BLOCK_PROBE_BYTES + MAX_CLUSTER_HEADER_BYTES, availableBytes);
        var response = yield requestRange(
          mediaUrl,
          probeStart,
          probeStart + probeBytes - 1,
          CUED_BLOCK_PROBE_BYTES + MAX_CLUSTER_HEADER_BYTES,
          0,
          requestContext2
        );
        var element = findCuedBlockElement(response.buffer, track);
        var absoluteStart = element ? probeStart + element.start : probeStart;
        var elementAvailableBytes = clusterEnd - absoluteStart;
        if (!element || element.totalSize > MAX_CUED_BLOCK_ELEMENT_BYTES || element.totalSize > elementAvailableBytes) {
          throw invalidCuePosition("CueRelativePosition referenced an invalid block element", {
            clusterPosition: cue.clusterPosition,
            relativePosition: cue.relativePosition
          });
        }
        var blockData = response.buffer.slice(element.start);
        if (blockData.length < element.totalSize) {
          blockData = (yield requestRange(
            mediaUrl,
            absoluteStart,
            absoluteStart + element.totalSize - 1,
            MAX_CUED_BLOCK_ELEMENT_BYTES,
            0,
            requestContext2
          )).buffer;
          element = readElement(blockData, 0, blockData.length, false);
        } else {
          blockData = blockData.slice(0, element.totalSize);
          element = readElement(blockData, 0, blockData.length, false);
        }
        if (!element) {
          throw invalidCuePosition("Cued subtitle block is truncated", {
            clusterPosition: cue.clusterPosition,
            relativePosition: cue.relativePosition
          });
        }
        return parseCuedBlock(blockData, element, track, cue, metadata.timecodeScaleNs);
      });
    }
    function loadCueFrames(mediaUrl, metadata, track, cues2, requestContext2) {
      return __async(this, null, function* () {
        var directCues = [];
        var fallbackPositions = [];
        cues2.forEach(function(cue) {
          if (cue.relativePosition == null) fallbackPositions.push(cue.clusterPosition);
          else directCues.push(cue);
        });
        var directResults = yield mapWithConcurrency(
          directCues,
          MAX_CONCURRENT_CUED_BLOCK_REQUESTS,
          function(cue) {
            return __async(this, null, function* () {
              if (requestContext2 && requestContext2.cancelled) {
                throw bitmapSubtitleError("REQUEST_SUPERSEDED", "Bitmap subtitle request was superseded");
              }
              var cacheKey = cuedFrameCacheKey(mediaUrl, track, cue);
              var cachedFrame = getCachedCuedFrame(cacheKey);
              if (cachedFrame) return { frame: cachedFrame };
              try {
                var frame = yield loadCuedBlockFrame(mediaUrl, metadata, track, cue, requestContext2);
                setCachedCuedFrame(cacheKey, frame);
                if (requestContext2 && requestContext2.cancelled) {
                  throw bitmapSubtitleError("REQUEST_SUPERSEDED", "Bitmap subtitle request was superseded");
                }
                return {
                  frame
                };
              } catch (error) {
                if (error && error.code === "INVALID_CUE_POSITION") {
                  return { fallbackClusterPosition: cue.clusterPosition };
                }
                throw error;
              }
            });
          }
        );
        var frames = [];
        directResults.forEach(function(result) {
          if (result.frame) frames.push(result.frame);
          if (result.fallbackClusterPosition != null) {
            fallbackPositions.push(result.fallbackClusterPosition);
          }
        });
        if (fallbackPositions.length) {
          var fallbackClusters = new Set(fallbackPositions);
          frames = frames.filter(function(frame) {
            return !fallbackClusters.has(frame.clusterPosition);
          });
          frames.push.apply(
            frames,
            yield loadClusterFrames(
              mediaUrl,
              metadata,
              track,
              Array.from(fallbackClusters),
              requestContext2
            )
          );
        }
        frames.sort(compareFrames);
        return frames;
      });
    }
    function compareFrames(left, right) {
      return left.timestampNs - right.timestampNs || left.clusterPosition - right.clusterPosition || left.blockOrder - right.blockOrder;
    }
    function uniqueFramesInRange(frames, startMs, endMs) {
      var uniqueFrames = [];
      var seen = /* @__PURE__ */ new Set();
      frames.forEach(function(frame) {
        if (frame.timestampMs < startMs || frame.timestampMs > endMs) return;
        var key = frame.clusterPosition + ":" + frame.blockOrder;
        if (seen.has(key)) return;
        seen.add(key);
        uniqueFrames.push(frame);
      });
      return uniqueFrames;
    }
    function isTextSubtitleTrack(track) {
      var codecId = String(track && track.codecId || "");
      return Boolean(
        track && track.type === 17 && (/^S_TEXT\//i.test(codecId) || isAssSubtitleCodec(codecId))
      );
    }
    function findTextSubtitleTrack(metadata, trackNumber, trackOrdinal) {
      var normalizedTrackNumber = Math.trunc(Number(trackNumber));
      if (Number.isFinite(normalizedTrackNumber) && normalizedTrackNumber > 0) {
        var exactTrack = metadata.tracks.find(function(entry) {
          return entry.number === normalizedTrackNumber && isTextSubtitleTrack(entry);
        });
        if (exactTrack) return exactTrack;
      }
      var normalizedTrackOrdinal = Math.trunc(Number(trackOrdinal));
      if (!Number.isFinite(normalizedTrackOrdinal) || normalizedTrackOrdinal < 0) {
        return null;
      }
      return metadata.tracks.filter(isTextSubtitleTrack)[normalizedTrackOrdinal] || null;
    }
    function isAssSubtitleCodec(value) {
      var text = String(value || "").trim();
      if (!text) return false;
      return (
        // S_ASS and S_SSA are the deprecated ids old Matroska files still use.
        /^S_(?:TEXT\/)?(?:ASS|SSA)$/i.test(text) || /^(?:text\/x-ass|application\/x-ass|text\/x-ssa|application\/x-ssa)$/i.test(text) || /^(?:ass|ssa|advanced substation alpha|substation alpha)$/i.test(text)
      );
    }
    function isAssTextSubtitleTrack(track) {
      return Boolean(
        track && (isAssSubtitleCodec(track.codecId) || isAssSubtitleCodec(track.codecName) || isAssSubtitleCodec(track.codec_name))
      );
    }
    function isIntegerField(value) {
      return /^-?\d+$/.test(String(value || "").trim());
    }
    function isOptionalIntegerField(value) {
      var text = String(value || "").trim();
      return text === "" || /^-?\d+$/.test(text);
    }
    function isMatroskaAssPacketShape(fields) {
      return fields.length >= 9 && isIntegerField(fields[0]) && isOptionalIntegerField(fields[1]) && isOptionalIntegerField(fields[4]) && isOptionalIntegerField(fields[5]) && isOptionalIntegerField(fields[6]);
    }
    function isAssTimestamp(value) {
      return /^\s*\d+:\d{1,2}:\d{1,2}[.:]\d{1,3}\s*$/.test(String(value || ""));
    }
    function isRawAssControlPayload(value, track) {
      var text = String(value || "").trim();
      if (!text) return false;
      var payload = text.replace(/^\s*(?:Dialogue|Comment)\s*:\s*/i, "");
      if (isAssTextSubtitleTrack(track) && isMatroskaAssPacketShape(payload.split(","))) {
        return false;
      }
      return /^\s*\d+\s*,\s*\d+\s*,\s*(?:Onscreen\d*|Screen)\s*,/i.test(payload) && payload.split(",").length >= 6;
    }
    function parseAssTimestampMs(value) {
      var match = String(value || "").trim().match(/^(\d+):(\d{1,2}):(\d{1,2})[.:](\d{1,3})$/);
      if (!match) return NaN;
      var fraction = (String(match[4] || "0") + "000").slice(0, 3);
      return Number(match[1]) * 36e5 + Number(match[2]) * 6e4 + Number(match[3]) * 1e3 + Number(fraction);
    }
    function textAfterCommaCount(value, commaCount) {
      var text = String(value || "");
      var offset = 0;
      for (var index = 0; index < commaCount; index += 1) {
        var comma = text.indexOf(",", offset);
        if (comma < 0) return "";
        offset = comma + 1;
      }
      return text.slice(offset);
    }
    function decodeTextSubtitlePayload(payload) {
      var bytes = Buffer.from(payload || []);
      var text;
      if (bytes.length >= 3 && bytes[0] === 239 && bytes[1] === 187 && bytes[2] === 191) {
        text = bytes.slice(3).toString("utf8");
      } else if (bytes.length >= 2 && bytes[0] === 255 && bytes[1] === 254) {
        text = bytes.slice(2).toString("utf16le");
      } else if (bytes.length >= 2 && bytes[0] === 254 && bytes[1] === 255) {
        var swapped = Buffer.alloc(bytes.length - 2);
        for (var index = 2; index + 1 < bytes.length; index += 2) {
          swapped[index - 2] = bytes[index + 1];
          swapped[index - 1] = bytes[index];
        }
        text = swapped.toString("utf16le");
      } else {
        text = bytes.toString("utf8");
      }
      return text.replace(/\0/g, "").replace(/^\uFEFF/, "").replace(/\r\n?/g, "\n").trim();
    }
    function normalizeTextSubtitlePayload(track, payload) {
      var text = decodeTextSubtitlePayload(payload);
      if (!text) return "";
      if (isAssTextSubtitleTrack(track) && isRawAssControlPayload(text, track)) {
        return "";
      }
      var assEvent = text.replace(/^\s*Dialogue\s*:\s*/i, "");
      var fields = assEvent.split(",");
      var hasLayeredAssTiming = fields.length >= 3 && /^(?:marked\s*=\s*)?-?\d+$/i.test(String(fields[0] || "").trim()) && isAssTimestamp(fields[1]) && isAssTimestamp(fields[2]);
      var hasShortAssTiming = fields.length >= 3 && isAssTimestamp(fields[0]) && isAssTimestamp(fields[1]);
      var hasPositionalAssShape = isAssTextSubtitleTrack(track) && !hasLayeredAssTiming && !hasShortAssTiming && isMatroskaAssPacketShape(fields);
      if (hasLayeredAssTiming) {
        text = textAfterCommaCount(assEvent, 9) || "";
      } else if (hasShortAssTiming) {
        text = textAfterCommaCount(assEvent, fields.length >= 9 ? 8 : 2) || "";
      } else if (hasPositionalAssShape) {
        text = textAfterCommaCount(assEvent, 8) || "";
      } else if (isAssTextSubtitleTrack(track)) {
        text = assEvent;
      }
      return text.replace(/\n{2,}/g, "\n").trim();
    }
    function hasAssOverrideTags(text) {
      return /\{[^}\r\n]*\\(?:[A-Za-z]|[1-4][A-Za-z])/.test(String(text || ""));
    }
    function hasAdvancedAssOverrideTags(text) {
      return /\{[^}\r\n]*\\(?!(?:an[1-9]\b|[NnHh]\b))[A-Za-z0-9]/i.test(String(text || ""));
    }
    function getEmbeddedAssCueDurationMs(frame) {
      var raw = decodeTextSubtitlePayload(frame && frame.payload);
      if (!raw) return 0;
      var event = raw.replace(/^\s*Dialogue\s*:\s*/i, "");
      var fields = event.split(",");
      var startIndex = -1;
      var endIndex = -1;
      if (fields.length >= 3 && isAssTimestamp(fields[1]) && isAssTimestamp(fields[2])) {
        startIndex = 1;
        endIndex = 2;
      } else if (fields.length >= 2 && isAssTimestamp(fields[0]) && isAssTimestamp(fields[1])) {
        startIndex = 0;
        endIndex = 1;
      }
      if (startIndex < 0) return 0;
      var startMs = parseAssTimestampMs(fields[startIndex]);
      var endMs = parseAssTimestampMs(fields[endIndex]);
      return Number.isFinite(startMs) && Number.isFinite(endMs) && endMs > startMs ? endMs - startMs : 0;
    }
    function getTextCueEndMs(frame, nextFrame) {
      var startMs = Number(frame && frame.timestampMs);
      if (!Number.isFinite(startMs)) return 0;
      var durationMs = Number(frame && frame.durationMs);
      if (Number.isFinite(durationMs) && durationMs > 0) {
        return startMs + Math.min(durationMs, MAX_TEXT_CUE_DURATION_MS);
      }
      var nextStartMs = Number(nextFrame && nextFrame.timestampMs);
      if (Number.isFinite(nextStartMs) && nextStartMs > startMs) {
        return Math.min(nextStartMs, startMs + MAX_TEXT_CUE_DURATION_MS);
      }
      var embeddedDurationMs = getEmbeddedAssCueDurationMs(frame);
      if (embeddedDurationMs > 0) {
        return startMs + Math.min(embeddedDurationMs, MAX_TEXT_CUE_DURATION_MS);
      }
      return startMs + DEFAULT_TEXT_CUE_DURATION_MS;
    }
    function selectTextFramesInRange(frames, startMs, endMs) {
      var contextStartMs = Math.max(0, startMs - 3e4);
      var candidates = uniqueFramesInRange(frames, contextStartMs, endMs);
      return candidates.filter(function(frame, index) {
        var cueEndMs = getTextCueEndMs(frame, candidates[index + 1]);
        return frame.timestampMs < endMs && cueEndMs > startMs;
      });
    }
    function formatAssTimestamp(timestampMs) {
      var total = Math.max(0, Math.round(Number(timestampMs) || 0));
      var hours = Math.floor(total / 36e5);
      var minutes = Math.floor(total % 36e5 / 6e4);
      var seconds = Math.floor(total % 6e4 / 1e3);
      var centiseconds = Math.floor(total % 1e3 / 10);
      return String(hours) + ":" + padLeft(minutes, 2) + ":" + padLeft(seconds, 2) + "." + padLeft(centiseconds, 2);
    }
    function buildDefaultAssHeader() {
      return [
        "[Script Info]",
        "ScriptType: v4.00+",
        "PlayResX: 1920",
        "PlayResY: 1080",
        "ScaledBorderAndShadow: yes",
        "",
        "[V4+ Styles]",
        "Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding",
        "Style: Default,Roboto,48,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,30,30,30,1",
        "",
        "[Events]",
        "Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text",
        ""
      ].join("\n");
    }
    function normalizeAssHeader(codecPrivate) {
      var header2 = Buffer.from(codecPrivate || []).slice(0, MAX_TEXT_CODEC_PRIVATE_BYTES).toString("utf8").replace(/\0/g, "").replace(/^\uFEFF/, "").replace(/\r\n?/g, "\n").split("\n").filter(function(line) {
        return !/^\s*Dialogue\s*:/i.test(line);
      }).join("\n").trim();
      var eventsIndex = header2.search(/^\s*\[Events\]\s*$/im);
      var eventsSection = eventsIndex >= 0 ? header2.slice(eventsIndex) : "";
      if (!/^\s*\[Script Info\]\s*$/im.test(header2) || !/^\s*\[V4(?:\+)? Styles(?:\+)?\]\s*$/im.test(header2) || eventsIndex < 0 || !/^\s*Format\s*:/im.test(eventsSection)) {
        return buildDefaultAssHeader();
      }
      var inEvents = false;
      return header2.split("\n").map(function(line) {
        if (/^\s*\[.*\]\s*$/.test(line)) {
          inEvents = /^\s*\[Events\]\s*$/i.test(line);
        }
        if (inEvents && /^\s*Format\s*:/i.test(line)) {
          return "Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text";
        }
        return line;
      }).join("\n") + "\n";
    }
    function getAssDialogueText(track, frame) {
      var raw = decodeTextSubtitlePayload(frame && frame.payload);
      if (!raw) return "";
      var event = raw.replace(/^\s*Dialogue\s*:\s*/i, "");
      var fields = event.split(",");
      if (fields.length >= 10 && isAssTimestamp(fields[1]) && isAssTimestamp(fields[2])) {
        return fields.slice(9).join(",").trim();
      }
      if (fields.length >= 9 && isAssTimestamp(fields[0]) && isAssTimestamp(fields[1]) && isAssTextSubtitleTrack(track)) {
        return fields.slice(8).join(",").trim();
      }
      return normalizeTextSubtitlePayload(track, frame && frame.payload);
    }
    function buildAssDialogueLine(track, frame, nextFrame) {
      var text = getAssDialogueText(track, frame);
      if (!text) return "";
      var startMs = Number(frame && frame.timestampMs);
      var endMs = getTextCueEndMs(frame, nextFrame);
      if (!Number.isFinite(startMs) || !Number.isFinite(endMs) || endMs <= startMs) return "";
      var raw = decodeTextSubtitlePayload(frame && frame.payload);
      var event = raw.replace(/^\s*Dialogue\s*:\s*/i, "");
      var fields = event.split(",");
      if (fields.length >= 10 && isAssTimestamp(fields[1]) && isAssTimestamp(fields[2])) {
        fields[1] = formatAssTimestamp(startMs);
        fields[2] = formatAssTimestamp(endMs);
        return "Dialogue: " + fields.slice(0, 9).concat(fields.slice(9).join(",")).join(",");
      }
      var hasShortTiming = fields.length >= 9 && isAssTimestamp(fields[0]) && isAssTimestamp(fields[1]);
      var hasPositionalShape = isAssTextSubtitleTrack(track) && isMatroskaAssPacketShape(fields);
      var hasStructuredFields = hasShortTiming || hasPositionalShape;
      var assText = text.replace(/\r?\n/g, "\\N");
      var layer = hasPositionalShape ? String(fields[1] || "").trim() || "0" : "0";
      var style = hasStructuredFields ? String(fields[2] || "").trim() || "Default" : "Default";
      var name = hasStructuredFields ? String(fields[3] || "").trim() : "";
      var marginL = hasStructuredFields ? String(fields[4] || "").trim() || "0" : "0";
      var marginR = hasStructuredFields ? String(fields[5] || "").trim() || "0" : "0";
      var marginV = hasStructuredFields ? String(fields[6] || "").trim() || "0" : "0";
      var effect = hasStructuredFields ? String(fields[7] || "").trim() : "";
      return "Dialogue: " + layer + "," + formatAssTimestamp(startMs) + "," + formatAssTimestamp(endMs) + "," + style + "," + name + "," + marginL + "," + marginR + "," + marginV + "," + effect + "," + assText;
    }
    function buildAssSubtitleBody(track, frames) {
      var events = [];
      frames.forEach(function(frame, index) {
        var line = buildAssDialogueLine(track, frame, frames[index + 1]);
        if (line) events.push(line);
      });
      return normalizeAssHeader(track && track.codecPrivate) + events.join("\n") + "\n";
    }
    function mapWithConcurrency(items, concurrency, iteratee) {
      return __async(this, null, function* () {
        var results = new Array(items.length);
        var nextIndex = 0;
        function worker() {
          return __async(this, null, function* () {
            while (nextIndex < items.length) {
              var index2 = nextIndex;
              nextIndex += 1;
              results[index2] = yield iteratee(items[index2], index2);
            }
          });
        }
        var workers = [];
        var workerCount = Math.min(Math.max(1, concurrency), items.length);
        for (var index = 0; index < workerCount; index += 1) {
          workers.push(worker());
        }
        yield Promise.all(workers);
        return results;
      });
    }
    function requestClusterRange(mediaUrl, absoluteStart, clusterSize, requestContext2) {
      var absoluteEnd = absoluteStart + clusterSize - 1;
      if (requestContext2) {
        return requestRange(mediaUrl, absoluteStart, absoluteEnd, MAX_CLUSTER_BYTES, 0, requestContext2);
      }
      var key = mediaUrl + "::" + absoluteStart + "::" + absoluteEnd;
      if (clusterRangeRequests.has(key)) return clusterRangeRequests.get(key);
      var request = requestRange(mediaUrl, absoluteStart, absoluteEnd, MAX_CLUSTER_BYTES);
      var trackedRequest = request.then(
        function(result) {
          if (clusterRangeRequests.get(key) === trackedRequest) clusterRangeRequests.delete(key);
          return result;
        },
        function(error) {
          if (clusterRangeRequests.get(key) === trackedRequest) clusterRangeRequests.delete(key);
          throw error;
        }
      );
      clusterRangeRequests.set(key, trackedRequest);
      return trackedRequest;
    }
    function parsePgsSegments(payload) {
      var segments = [];
      var offset = 0;
      while (offset < payload.length) {
        if (offset + 3 > payload.length) {
          throw bitmapSubtitleError("INVALID_PGS", "PGS block ended inside a segment header");
        }
        var segmentType = payload[offset];
        var segmentSize = payload.readUInt16BE(offset + 1);
        var segmentEnd = offset + 3 + segmentSize;
        if (segmentEnd > payload.length) {
          throw bitmapSubtitleError("INVALID_PGS", "PGS segment exceeds its Matroska block");
        }
        var compositionState = null;
        if (segmentType === PGS_SEGMENT_PRESENTATION_COMPOSITION && segmentSize >= 8) {
          compositionState = payload[offset + 3 + 7];
        }
        segments.push({
          type: segmentType,
          size: segmentSize,
          compositionState,
          data: payload.slice(offset, segmentEnd)
        });
        offset = segmentEnd;
      }
      if (!segments.length) {
        throw bitmapSubtitleError("INVALID_PGS", "Matroska block contained no PGS segments");
      }
      return segments;
    }
    function getPgsFrameSyncState(frame) {
      var segments = parsePgsSegments(frame.payload);
      for (var index = 0; index < segments.length; index += 1) {
        var state = segments[index].compositionState;
        if (state === PGS_COMPOSITION_STATE_EPOCH_START || state === PGS_COMPOSITION_STATE_ACQUISITION_POINT) {
          return state;
        }
      }
      return null;
    }
    function findLatestPgsSyncFrame(frames, startMs) {
      for (var index = frames.length - 1; index >= 0; index -= 1) {
        var frame = frames[index];
        if (frame.timestampMs <= startMs && getPgsFrameSyncState(frame) != null) {
          return frame;
        }
      }
      return null;
    }
    function findFirstPgsSyncFrame(frames, startMs, endMs) {
      for (var index = 0; index < frames.length; index += 1) {
        var frame = frames[index];
        if (frame.timestampMs >= startMs && frame.timestampMs <= endMs && getPgsFrameSyncState(frame) != null) {
          return frame;
        }
      }
      return null;
    }
    function getPgsSyncType(frame) {
      var state = frame ? getPgsFrameSyncState(frame) : null;
      if (state === PGS_COMPOSITION_STATE_EPOCH_START) return "epoch";
      if (state === PGS_COMPOSITION_STATE_ACQUISITION_POINT) return "acquisition";
      return null;
    }
    function appendPgsSupSegment(chunks, timestampNs, segmentData) {
      var pts = Math.floor(timestampNs * 9 / 1e5) % PGS_TIMESTAMP_WRAP;
      if (!Number.isFinite(pts) || pts < 0) {
        throw bitmapSubtitleError("INVALID_TIMESTAMP", "PGS timestamp is outside its valid range");
      }
      var header2 = Buffer.alloc(10);
      header2.writeUInt16BE(20551, 0);
      header2.writeUInt32BE(pts >>> 0, 2);
      header2.writeUInt32BE(0, 6);
      chunks.push(header2, segmentData);
      return header2.length + segmentData.length;
    }
    function serializePgsFrames(frames) {
      var chunks = [];
      var segmentCount = 0;
      var outputLength = 0;
      frames.forEach(function(frame) {
        parsePgsSegments(frame.payload).forEach(function(segment) {
          outputLength += appendPgsSupSegment(chunks, frame.timestampNs, segment.data);
          segmentCount += 1;
          if (outputLength > MAX_WINDOW_BYTES) {
            throw bitmapSubtitleError("WINDOW_TOO_LARGE", "PGS window exceeded its safety limit");
          }
        });
      });
      return {
        data: Buffer.concat(chunks),
        segmentCount
      };
    }
    function findPgsContext(mediaUrl, metadata, track, startMs, endMs, requestContext2) {
      return __async(this, null, function* () {
        var trackCues = getTrackCues(metadata, track.number);
        if (!trackCues.length) {
          throw bitmapSubtitleError("TRACK_CUES_NOT_FOUND", "PGS track has no seekable cue entries");
        }
        var cueIndex = -1;
        for (var index = 0; index < trackCues.length; index += 1) {
          if (trackCues[index].timeMs <= startMs) cueIndex = index;
          else break;
        }
        var scannedCues = 0;
        var earliestAllowedMs = Math.max(0, startMs - PGS_MAX_SYNC_LOOKBACK_MS);
        while (cueIndex >= 0 && trackCues[cueIndex].timeMs >= earliestAllowedMs && scannedCues < PGS_MAX_SYNC_SCAN_CUES) {
          var batchStart = Math.max(0, cueIndex - PGS_SYNC_SCAN_BATCH_CUES + 1);
          var batch = trackCues.slice(batchStart, cueIndex + 1).filter(function(cue) {
            return cue.timeMs >= earliestAllowedMs || cue.timeMs === 0;
          });
          if (!batch.length) break;
          var frames = yield loadCueFrames(mediaUrl, metadata, track, batch, requestContext2);
          var syncFrame = findLatestPgsSyncFrame(frames, startMs);
          if (syncFrame) {
            return {
              timestampMs: syncFrame.timestampMs,
              clusterPosition: syncFrame.clusterPosition,
              trackCues,
              syncType: getPgsSyncType(syncFrame),
              prefetchedFrames: frames
            };
          }
          scannedCues += batch.length;
          if (batchStart === 0) break;
          cueIndex = batchStart - 1;
        }
        var requestedCues = trackCues.filter(function(cue) {
          return cue.timeMs >= startMs && cue.timeMs <= endMs;
        });
        if (!requestedCues.length) {
          return { empty: true, trackCues, syncType: "empty" };
        }
        var requestedFrames = yield loadCueFrames(
          mediaUrl,
          metadata,
          track,
          requestedCues,
          requestContext2
        );
        var futureSyncFrame = findFirstPgsSyncFrame(requestedFrames, startMs, endMs);
        if (futureSyncFrame) {
          return {
            timestampMs: futureSyncFrame.timestampMs,
            clusterPosition: futureSyncFrame.clusterPosition,
            trackCues,
            syncType: getPgsSyncType(futureSyncFrame),
            prefetchedFrames: requestedFrames
          };
        }
        throw bitmapSubtitleError(
          "PGS_SYNC_NOT_FOUND",
          "PGS epoch or acquisition point was not found within the bounded seek context",
          { startMs, lookbackMs: PGS_MAX_SYNC_LOOKBACK_MS, scannedCues }
        );
      });
    }
    function encodePts(timestampMs) {
      var pts = timestampMs * 90 % 8589934592;
      return Buffer.from([
        (Math.floor(pts / 1073741824) & 7) << 1 | 33,
        Math.floor(pts / 4194304) & 255,
        (Math.floor(pts / 32768) & 127) << 1 | 1,
        Math.floor(pts / 128) & 255,
        (pts & 127) << 1 | 1
      ]);
    }
    function appendPesPacket(chunks, timestampMs, payload) {
      var maxPayloadBytes = 65535 - 9;
      var payloadOffset = 0;
      var bytesWritten = 0;
      do {
        var payloadChunk = payload.slice(payloadOffset, payloadOffset + maxPayloadBytes);
        var pesLength = payloadChunk.length + 9;
        var header2 = Buffer.alloc(6);
        header2.writeUInt32BE(445, 0);
        header2.writeUInt16BE(pesLength, 4);
        var packetChunks = [
          MPEG_PACK_HEADER,
          header2,
          Buffer.from([128, 128, 5]),
          encodePts(timestampMs),
          Buffer.from([32]),
          payloadChunk
        ];
        chunks.push.apply(chunks, packetChunks);
        bytesWritten += packetChunks.reduce(function(sum, chunk) {
          return sum + chunk.length;
        }, 0);
        payloadOffset += payloadChunk.length;
      } while (payloadOffset < payload.length);
      return bytesWritten;
    }
    function padLeft(value, width) {
      var text = String(value);
      while (text.length < width) text = "0" + text;
      return text;
    }
    function formatTimestamp(timestampMs) {
      var total = Math.max(0, Math.round(timestampMs));
      var hours = Math.floor(total / 36e5);
      var minutes = Math.floor(total % 36e5 / 6e4);
      var seconds = Math.floor(total % 6e4 / 1e3);
      var millis = total % 1e3;
      return padLeft(hours, 2) + ":" + padLeft(minutes, 2) + ":" + padLeft(seconds, 2) + ":" + padLeft(millis, 3);
    }
    function formatVttTimestamp(timestampMs) {
      return formatTimestamp(timestampMs).replace(/:(\d{3})$/, ".$1");
    }
    function sanitizePlainTextAssCue(text) {
      var source2 = String(text || "");
      var drawing = false;
      var output = "";
      var offset = 0;
      var blocks = /\{([^}]*)\}/g;
      var match;
      while (match = blocks.exec(source2)) {
        if (!drawing) output += source2.slice(offset, match.index);
        var block = match[1];
        var depth = 0;
        for (var index = 0; index < block.length; index += 1) {
          var character = block[index];
          if (character === "(") depth += 1;
          else if (character === ")") depth = Math.max(0, depth - 1);
          else if (character === "\\" && depth === 0) {
            var tag = block.slice(index + 1);
            var mode = /^p(-?\d+)(?=\\|\s|$)/.exec(tag);
            if (mode) drawing = Number(mode[1]) > 0;
            else if (tag[0] === "r") drawing = false;
          }
        }
        offset = blocks.lastIndex;
      }
      if (!drawing) output += source2.slice(offset);
      return output.replace(/\\[Nn]/g, "\n").replace(/\\h/g, " ").trim();
    }
    function buildTextSubtitleWindowPayload(track, frames, startMs, endMs, options) {
      var cueBlocks = [];
      var outputBytes = Buffer.byteLength("WEBVTT\n\n", "utf8");
      var hasOverrides = false;
      var hasAdvancedOverrides = false;
      frames.forEach(function(frame, index) {
        var rawText = normalizeTextSubtitlePayload(track, frame.payload);
        if (!rawText) return;
        var assContext = isAssTextSubtitleTrack(track) || hasAssOverrideTags(rawText);
        hasOverrides = hasOverrides || hasAssOverrideTags(rawText);
        hasAdvancedOverrides = hasAdvancedOverrides || hasAdvancedAssOverrideTags(rawText);
        var text = assContext ? sanitizePlainTextAssCue(rawText) : rawText;
        if (!text) return;
        var cueStartMs = Number(frame.timestampMs);
        var cueEndMs = getTextCueEndMs(frame, frames[index + 1]);
        if (!Number.isFinite(cueStartMs) || cueEndMs <= startMs || cueStartMs >= endMs) return;
        var block = [
          String(cueBlocks.length + 1),
          formatVttTimestamp(Math.max(0, cueStartMs)) + " --> " + formatVttTimestamp(Math.max(cueStartMs + 1, Math.min(endMs, cueEndMs))),
          text
        ].join("\n");
        var blockBytes = Buffer.byteLength(block, "utf8") + (cueBlocks.length ? 2 : 0);
        if (outputBytes + blockBytes + 2 > MAX_TEXT_SUBTITLE_WINDOW_BYTES) {
          throw bitmapSubtitleError(
            "TEXT_WINDOW_TOO_LARGE",
            "Embedded text subtitle window exceeded its safety limit"
          );
        }
        outputBytes += blockBytes;
        cueBlocks.push(block);
      });
      var body = "WEBVTT\n\n" + (cueBlocks.length ? cueBlocks.join("\n\n") + "\n\n" : "");
      var includeAssBody = Boolean(options && options.includeAssBody) || isAssTextSubtitleTrack(track) || hasAdvancedOverrides;
      var assBody = includeAssBody ? buildAssSubtitleBody(track, frames) : "";
      if (Buffer.byteLength(assBody, "utf8") > MAX_TEXT_ASS_BODY_BYTES) {
        throw bitmapSubtitleError(
          "TEXT_ASS_WINDOW_TOO_LARGE",
          "Embedded ASS subtitle window exceeded its safety limit"
        );
      }
      return {
        format: "vtt",
        cueCount: cueBlocks.length,
        body,
        bodyBytes: Buffer.byteLength(body, "utf8"),
        bodyTruncated: false,
        hasAssOverrideTags: hasOverrides,
        hasAdvancedAssOverrideTags: hasAdvancedOverrides,
        assBody
      };
    }
    function normalizeIdxHeader(codecPrivate) {
      return codecPrivate.toString("utf8").replace(/\r\n?/g, "\n").split("\n").map(function(line) {
        return line.replace(/\0/g, "").trim();
      }).filter(function(line) {
        return line && !/^timestamp:/i.test(line);
      }).join("\n") + "\n";
    }
    function buildVobSubWindowPayload(track, frames) {
      if (!track.codecPrivate.length) {
        throw bitmapSubtitleError("MISSING_CODEC_PRIVATE", "VOBSUB track has no IDX metadata");
      }
      var chunks = [];
      var idxContent = normalizeIdxHeader(track.codecPrivate);
      var outputLength = 0;
      frames.forEach(function(frame) {
        if (!validateVobSubPayload(frame.payload)) {
          throw bitmapSubtitleError(
            "INVALID_VOBSUB",
            "Matroska block contained an invalid VOBSUB packet"
          );
        }
        idxContent += "timestamp: " + formatTimestamp(frame.timestampMs) + ", filepos: " + padLeft(outputLength.toString(16).toUpperCase(), 8) + "\n";
        outputLength += appendPesPacket(chunks, frame.timestampMs, frame.payload);
        if (outputLength > MAX_WINDOW_BYTES) {
          throw bitmapSubtitleError("WINDOW_TOO_LARGE", "VOBSUB window exceeded its safety limit");
        }
      });
      var subData = Buffer.concat(chunks);
      return {
        format: "vobsub",
        cueCount: frames.length,
        idxContent,
        subBase64: subData.toString("base64"),
        subBytes: subData.length
      };
    }
    function buildPgsWindowPayload(frames) {
      var serialized = serializePgsFrames(frames);
      return {
        format: "pgs",
        cueCount: frames.length,
        segmentCount: serialized.segmentCount,
        supBase64: serialized.data.toString("base64"),
        supBytes: serialized.data.length
      };
    }
    function buildWindow(mediaUrl, trackNumber, startSeconds, endSeconds, requestContext2) {
      return __async(this, null, function* () {
        var metadata = yield loadMetadata(mediaUrl);
        var track = metadata.tracks.find(function(entry) {
          return entry.number === trackNumber && isBitmapSubtitleTrack(entry);
        });
        if (!track) {
          throw bitmapSubtitleError("TRACK_NOT_FOUND", "Requested bitmap subtitle track was not found");
        }
        var format = getBitmapSubtitleFormat(track);
        var startMs = Math.max(0, Math.floor(startSeconds * 1e3));
        var endMs = Math.max(startMs + 1e3, Math.floor(endSeconds * 1e3));
        var contextStartMs = Math.max(0, startMs - 3e4);
        var contextType = format === "pgs" ? null : "vobsub";
        var positions;
        var pgsCues = null;
        var prefetchedFrames = null;
        if (format === "pgs") {
          var context2 = yield findPgsContext(mediaUrl, metadata, track, startMs, endMs, requestContext2);
          contextType = context2.syncType;
          if (context2.empty) {
            contextStartMs = startMs;
            positions = [];
          } else {
            contextStartMs = context2.timestampMs;
            prefetchedFrames = context2.prefetchedFrames || null;
            pgsCues = context2.trackCues.filter(function(cue) {
              return cue.timeMs >= contextStartMs && cue.timeMs <= endMs;
            });
            if (!pgsCues.some(function(cue) {
              return cue.clusterPosition === context2.clusterPosition;
            })) {
              var contextCue = context2.trackCues.find(function(cue) {
                return cue.clusterPosition === context2.clusterPosition;
              });
              if (contextCue) pgsCues.unshift(contextCue);
            }
          }
        } else {
          positions = selectClusterPositions(metadata, trackNumber, startMs, endMs);
        }
        var loadedFrames;
        if (format === "pgs") {
          var prefetchedKeys = new Set(
            (prefetchedFrames || []).map(function(frame) {
              return cuePositionKey(frame);
            })
          );
          var remainingCues = (pgsCues || []).filter(function(cue) {
            return !prefetchedKeys.has(cuePositionKey(cue));
          });
          loadedFrames = (prefetchedFrames || []).concat(
            yield loadCueFrames(mediaUrl, metadata, track, remainingCues, requestContext2)
          );
          loadedFrames.sort(compareFrames);
        } else {
          loadedFrames = yield loadClusterFrames(mediaUrl, metadata, track, positions, requestContext2);
        }
        var frames = uniqueFramesInRange(loadedFrames, contextStartMs, endMs);
        var payload = format === "pgs" ? buildPgsWindowPayload(frames) : buildVobSubWindowPayload(track, frames);
        return Object.assign(payload, {
          trackNumber,
          language: track.language || "",
          name: track.name || "",
          windowStartSeconds: startMs / 1e3,
          windowEndSeconds: endMs / 1e3,
          contextStartSeconds: contextStartMs / 1e3,
          contextType
        });
      });
    }
    function buildTextWindow(mediaUrl, trackNumber, trackOrdinal, startSeconds, endSeconds, includeAssBody, requestContext2) {
      return __async(this, null, function* () {
        var metadata = yield loadMetadata(mediaUrl);
        var track = findTextSubtitleTrack(metadata, trackNumber, trackOrdinal);
        if (!track) {
          throw bitmapSubtitleError(
            "TRACK_NOT_FOUND",
            "Requested embedded text subtitle track was not found"
          );
        }
        var startMs = Math.max(0, Math.floor(startSeconds * 1e3));
        var endMs = Math.max(startMs + 1e3, Math.floor(endSeconds * 1e3));
        var resolvedTrackNumber = track.number;
        var cues2 = selectTextSubtitleCues(metadata, resolvedTrackNumber, startMs, endMs);
        var loadedFrames = yield loadCueFrames(mediaUrl, metadata, track, cues2, requestContext2);
        var frames = selectTextFramesInRange(loadedFrames, startMs, endMs);
        var payload = buildTextSubtitleWindowPayload(track, frames, startMs, endMs, {
          includeAssBody
        });
        return Object.assign(payload, {
          trackNumber: resolvedTrackNumber,
          codecId: track.codecId || "",
          language: track.language || "",
          name: track.name || "",
          windowStartSeconds: startMs / 1e3,
          windowEndSeconds: endMs / 1e3,
          contextStartSeconds: Math.max(0, startMs - 3e4) / 1e3
        });
      });
    }
    function getEmbeddedTextSubtitleWindow(options) {
      return __async(this, null, function* () {
        var mediaUrl = normalizeMediaUrl(options && options.url);
        var trackNumber = Math.trunc(Number(options && options.trackNumber));
        var trackOrdinal = Math.trunc(Number(options && options.trackOrdinal));
        var startSeconds = Math.max(0, Number(options && options.startSeconds) || 0);
        var includeAssBody = Boolean(options && options.includeAssBody);
        var requestedEnd = Number(options && options.endSeconds);
        var endSeconds = Number.isFinite(requestedEnd) ? Math.min(startSeconds + 180, Math.max(startSeconds + 1, requestedEnd)) : startSeconds + 120;
        if ((!Number.isFinite(trackNumber) || trackNumber <= 0) && (!Number.isFinite(trackOrdinal) || trackOrdinal < 0)) {
          throw bitmapSubtitleError(
            "INVALID_TRACK",
            "Embedded text subtitle track number or ordinal is invalid"
          );
        }
        var normalizedWindow = normalizeWindowRange(startSeconds, endSeconds);
        var bucketStart = normalizedWindow.startSeconds;
        var bucketEnd = normalizedWindow.endSeconds;
        var trackKey = Number.isFinite(trackNumber) && trackNumber > 0 ? "number:" + trackNumber : "ordinal:" + trackOrdinal;
        var activeKey = mediaUrl + "::" + trackKey;
        var cacheKey = mediaUrl + "::" + trackKey + "::" + bucketStart + "::" + bucketEnd + "::ass=" + (includeAssBody ? "1" : "0");
        var cached = getCached(textWindowCache, cacheKey);
        if (cached) {
          cancelActiveTextWindowRequest(activeKey);
          return cached;
        }
        if (textWindowRequests.has(cacheKey)) return textWindowRequests.get(cacheKey);
        cancelActiveTextWindowRequest(activeKey);
        var requestContext2 = { cancelled: false, requests: /* @__PURE__ */ new Set(), cacheKey };
        activeTextWindowRequests.set(activeKey, requestContext2);
        var request = buildTextWindow(
          mediaUrl,
          trackNumber,
          trackOrdinal,
          bucketStart,
          bucketEnd,
          includeAssBody,
          requestContext2
        );
        textWindowRequests.set(cacheKey, request);
        try {
          var result = yield request;
          setCached(textWindowCache, cacheKey, result, WINDOW_CACHE_TTL_MS, MAX_WINDOW_CACHE_ENTRIES);
          return result;
        } finally {
          if (textWindowRequests.get(cacheKey) === request) textWindowRequests.delete(cacheKey);
          if (activeTextWindowRequests.get(activeKey) === requestContext2) {
            activeTextWindowRequests.delete(activeKey);
          }
        }
      });
    }
    function getEmbeddedTextSubtitleTimeline(options) {
      return __async(this, null, function* () {
        var mediaUrl = normalizeMediaUrl(options && options.url);
        var metadata = yield loadMetadata(mediaUrl);
        var track = selectTimelineTextTrack(
          metadata,
          options && options.trackNumber,
          options && options.trackOrdinal
        );
        if (!track) {
          throw bitmapSubtitleError(
            "TRACK_NOT_FOUND",
            "No usable embedded text subtitle track was found"
          );
        }
        return Object.assign(buildTextSubtitleTimelinePayload(metadata, track), {
          returnValue: true
        });
      });
    }
    function getBitmapSubtitleWindow(options) {
      return __async(this, null, function* () {
        var mediaUrl = normalizeMediaUrl(options && options.url);
        var trackNumber = Math.trunc(Number(options && options.trackNumber));
        var startSeconds = Math.max(0, Number(options && options.startSeconds) || 0);
        var requestedEnd = Number(options && options.endSeconds);
        var endSeconds = Number.isFinite(requestedEnd) ? Math.min(startSeconds + 180, Math.max(startSeconds + 1, requestedEnd)) : startSeconds + 120;
        if (!Number.isFinite(trackNumber) || trackNumber <= 0) {
          throw bitmapSubtitleError("INVALID_TRACK", "Bitmap subtitle track number is invalid");
        }
        var normalizedWindow = normalizeWindowRange(startSeconds, endSeconds);
        var bucketStart = normalizedWindow.startSeconds;
        var bucketEnd = normalizedWindow.endSeconds;
        var cacheKey = mediaUrl + "::" + trackNumber + "::" + bucketStart + "::" + bucketEnd;
        var activeKey = mediaUrl + "::" + trackNumber;
        var cached = getCached(windowCache, cacheKey);
        if (cached) {
          cancelActivePgsWindowRequest(activeKey);
          return cached;
        }
        if (windowRequests.has(cacheKey)) return windowRequests.get(cacheKey);
        cancelActivePgsWindowRequest(activeKey);
        var requestContext2 = { cancelled: false, requests: /* @__PURE__ */ new Set() };
        activePgsWindowRequests.set(activeKey, requestContext2);
        var request = buildWindow(mediaUrl, trackNumber, bucketStart, bucketEnd, requestContext2);
        windowRequests.set(cacheKey, request);
        try {
          var result = yield request;
          setCached(windowCache, cacheKey, result, WINDOW_CACHE_TTL_MS, MAX_WINDOW_CACHE_ENTRIES);
          return result;
        } finally {
          windowRequests.delete(cacheKey);
          if (activePgsWindowRequests.get(activeKey) === requestContext2) {
            activePgsWindowRequests.delete(activeKey);
          }
        }
      });
    }
    function normalizeWindowRange(startSeconds, endSeconds) {
      var bucketStart = Math.floor(Math.max(0, startSeconds) / WINDOW_BUCKET_SECONDS) * WINDOW_BUCKET_SECONDS;
      var quantizedEnd = Math.ceil(Math.max(bucketStart + 1, endSeconds) / WINDOW_END_QUANTUM_SECONDS) * WINDOW_END_QUANTUM_SECONDS;
      var bucketEnd = Math.max(bucketStart + MIN_WINDOW_SECONDS, quantizedEnd);
      bucketEnd = Math.min(bucketStart + MAX_WINDOW_SECONDS, bucketEnd);
      return { startSeconds: bucketStart, endSeconds: bucketEnd };
    }
    function cancelActivePgsWindowRequest(activeKey) {
      var requestContext2 = activePgsWindowRequests.get(activeKey);
      if (!requestContext2) return;
      cancelRequestContext(requestContext2);
      activePgsWindowRequests.delete(activeKey);
    }
    function cancelActiveTextWindowRequest(activeKey) {
      var requestContext2 = activeTextWindowRequests.get(activeKey);
      if (!requestContext2) return;
      cancelRequestContext(requestContext2);
      if (requestContext2.cacheKey) {
        textWindowRequests.delete(requestContext2.cacheKey);
      }
      activeTextWindowRequests.delete(activeKey);
    }
    function cancelRequestContext(requestContext2) {
      requestContext2.cancelled = true;
      requestContext2.requests.forEach(function(activeRequest) {
        destroyClientRequest(
          activeRequest,
          bitmapSubtitleError("REQUEST_SUPERSEDED", "Bitmap subtitle request was superseded")
        );
      });
      requestContext2.requests.clear();
    }
    function prepareBitmapSubtitleSource(options) {
      return __async(this, null, function* () {
        var mediaUrl = normalizeMediaUrl(options && options.url);
        var metadata = yield loadMetadata(mediaUrl);
        var bitmapTracks = metadata.tracks.filter(function(track) {
          return isBitmapSubtitleTrack(track);
        });
        return {
          prepared: true,
          bitmapTrackCount: bitmapTracks.length,
          bitmapFormats: Array.from(
            new Set(
              bitmapTracks.map(function(track) {
                return getBitmapSubtitleFormat(track);
              })
            )
          ),
          cueCount: metadata.cues.length
        };
      });
    }
    function clearBitmapSubtitleCaches() {
      metadataCache.clear();
      metadataRequests.clear();
      windowCache.clear();
      windowRequests.clear();
      textWindowCache.clear();
      textWindowRequests.clear();
      cuedFrameCache.clear();
      cuedFrameCacheBytes = 0;
      clusterRangeRequests.clear();
      Array.from(activeTextWindowRequests.keys()).forEach(function(activeKey) {
        cancelActiveTextWindowRequest(activeKey);
      });
      Array.from(activePgsWindowRequests.keys()).forEach(function(activeKey) {
        cancelActivePgsWindowRequest(activeKey);
      });
    }
    module2.exports = {
      matroska: {
        parseHeader,
        parseCues,
        readElement,
        requestRange,
        cancelRequestContext
      },
      getBitmapSubtitleWindow,
      getEmbeddedTextSubtitleWindow,
      getEmbeddedTextSubtitleTimeline,
      prepareBitmapSubtitleSource,
      clearBitmapSubtitleCaches,
      _test: {
        legacyTrustedCa,
        parseHeader,
        parseCues,
        parseCluster,
        getTrackCues,
        selectTimelineTextTrack,
        buildTextSubtitleTimelinePayload,
        loadCueFrames,
        requestRange,
        cancelRequestContext,
        getBitmapSubtitleFormat,
        isTextSubtitleTrack,
        isAssTextSubtitleTrack,
        normalizeTextSubtitlePayload,
        hasAssOverrideTags,
        hasAdvancedAssOverrideTags,
        buildTextSubtitleWindowPayload,
        buildAssSubtitleBody,
        getTextCueEndMs,
        parsePgsSegments,
        getPgsFrameSyncState,
        findLatestPgsSyncFrame,
        findFirstPgsSyncFrame,
        appendPgsSupSegment,
        serializePgsFrames,
        buildVobSubWindowPayload,
        buildPgsWindowPayload,
        normalizeIdxHeader,
        appendPesPacket,
        normalizeWindowRange,
        mapWithConcurrency,
        formatTimestamp,
        readElement
      }
    };
  }
});

// packages/smart-tv/converter/src/audioTranscodeMatroska.js
var require_audioTranscodeMatroska = __commonJS({
  "packages/smart-tv/converter/src/audioTranscodeMatroska.js"(exports2, module2) {
    "use strict";
    var t2 = require_bitmapSubtitles().matroska;
    function children(b, s, end) {
      const out = [];
      while (s < end) {
        const e = t2.readElement(b, s, end, false);
        if (!e || e.truncated) throw Error("truncated");
        out.push(e);
        s = e.declaredDataEnd;
      }
      return out;
    }
    function size(n, w) {
      if (!w) for (w = 1; w <= 8 && n >= __pow(2, 7 * w) - 1; w++) ;
      if (n >= __pow(2, 7 * w) - 1) throw Error("size");
      const b = Buffer.alloc(w);
      for (let i = w - 1; i >= 0; i--) {
        b[i] = n % 256;
        n = Math.floor(n / 256);
      }
      b[0] |= 1 << 8 - w;
      return b;
    }
    function voidPad(n) {
      for (let w = 1; w <= 8; w++) {
        const p = n - w - 1;
        if (p >= 0 && p < __pow(2, 7 * w) - 1)
          return Buffer.concat([Buffer.from([236]), size(p, w), Buffer.alloc(p)]);
      }
      throw Error("padding");
    }
    function vint(b, p, signed) {
      let w = 1;
      for (; w <= 8 && !(b[p] & 1 << 8 - w); w++) ;
      if (w > 8 || p + w > b.length) throw Error("vint");
      let n = b[p] & (1 << 8 - w) - 1;
      for (let i = 1; i < w; i++) n = n * 256 + b[p + i];
      return { n: signed ? n - (__pow(2, 7 * w - 1) - 1) : n, w };
    }
    function packets(b, e) {
      let p = e.dataStart;
      const tn = vint(b, p);
      p += tn.w;
      const relative = b.readInt16BE(p), flags = b[p + 2];
      p += 3;
      const lace = flags & 6, sizes = [];
      if (!lace) sizes.push(e.dataEnd - p);
      else {
        const count = b[p++] + 1;
        if (lace === 4) {
          if ((e.dataEnd - p) % count) throw Error("fixed-lacing");
          for (let i = 0; i < count; i++) sizes.push((e.dataEnd - p) / count);
        } else {
          let total = 0;
          for (let i = 0; i < count - 1; i++) {
            let n;
            if (lace === 2) {
              n = 0;
              let x;
              do {
                x = b[p++];
                n += x;
              } while (x === 255 && p < e.dataEnd);
            } else {
              let v = vint(b, p, i !== 0);
              p += v.w;
              n = i === 0 ? v.n : sizes[i - 1] + v.n;
            }
            if (n < 0 || n > 1048576) throw Error("packet-size");
            sizes.push(n);
            total += n;
          }
          sizes.push(e.dataEnd - p - total);
        }
      }
      const frames = [];
      for (const n of sizes) {
        if (n < 0 || p + n > e.dataEnd) throw Error("lacing");
        frames.push(b.subarray(p, p + n));
        p += n;
      }
      if (p !== e.dataEnd) throw Error("lacing-end");
      return { track: tn.n, relative, frames };
    }
    function dtsSamples(b) {
      if (b.length < 8 || b.readUInt32BE(0) !== 2147385345) throw Error("dts-header");
      return (((b[4] & 1) << 6 | b[5] >> 2) + 1) * 32;
    }
    function flacSamples(b) {
      if (b.length < 6 || b[0] !== 255 || (b[1] & 254) !== 248) throw Error("flac-header");
      const code = b[2] >> 4;
      if (code === 1) return 192;
      if (code >= 2 && code <= 5) return 576 << code - 2;
      if (code >= 8) return 256 << code - 8;
      if (code !== 6 && code !== 7) throw Error("flac-block-size");
      let ones = 0;
      while (ones < 8 && b[4] & 128 >> ones) ones++;
      const p = 4 + (ones || 1);
      if (p + (code === 7 ? 2 : 1) > b.length) throw Error("flac-header");
      return (code === 7 ? b.readUInt16BE(p) : b[p]) + 1;
    }
    function trueHdSamples(b) {
      if (b.length < 8 || (b.readUInt16BE(0) & 4095) * 2 !== b.length) throw Error("truehd-header");
      if (b.readUInt32BE(4) === 4168249274 && (b.length < 9 || b[8] >> 4 !== 0))
        throw Error("truehd-rate");
      return 40;
    }
    function parse(b, start, track, format, rate) {
      const samples = format === "truehd" ? trueHdSamples : format === "flac" ? flacSamples : dtsSamples;
      const perMs = (rate || 48e3) / 1e3;
      const slots = [], input2 = [];
      let sourceSamples = 0;
      let first = null, last = null;
      const inputPts = [];
      let previousSlot = null;
      for (const c of children(b, 0, b.length)) {
        if (c.id !== 524531317) continue;
        const list = children(b, c.dataStart, c.dataEnd), tc = list.find((e) => e.id === 231);
        let clock = 0;
        for (let i = tc.dataStart; i < tc.dataEnd; i++) clock = clock * 256 + b[i];
        for (const e of list) {
          if (e.id === 191) {
            slots.push({ e, crc: true });
            continue;
          }
          const block = e.id === 163 ? e : e.id === 160 ? children(b, e.dataStart, e.dataEnd).find((x) => x.id === 161) : null;
          if (!block) {
            previousSlot = null;
            continue;
          }
          const p = packets(b, block);
          if (p.track !== track) {
            previousSlot = null;
            continue;
          }
          if (format === "truehd" && input2.length + p.frames.length > 16384)
            throw Error("audio-packet-budget");
          const pts = clock + p.relative, duration = p.frames.reduce((n, f) => n + samples(f) / perMs, 0);
          const sampleCount = p.frames.reduce((n, f) => n + samples(f), 0);
          sourceSamples += sampleCount;
          if (format === "truehd" && (previousSlot == null ? void 0 : previousSlot.e.declaredDataEnd) === e.start) {
            previousSlot.e = __spreadProps(__spreadValues({}, previousSlot.e), { declaredDataEnd: e.declaredDataEnd });
            previousSlot.end = pts + duration;
            previousSlot.sampleCount += sampleCount;
          } else {
            previousSlot = { e, clock, pts, end: pts + duration, cluster: c.start, sampleCount };
            slots.push(previousSlot);
          }
          if (format === "truehd") p.frames.forEach((f, i) => inputPts.push(pts + i * 40 / 48));
          Array.prototype.push.apply(input2, p.frames);
          if (first === null) first = pts;
          last = pts + duration;
        }
      }
      if (first === null) throw Error("no-audio");
      return {
        start,
        b,
        slots,
        input: input2,
        inputPts,
        first,
        last,
        sourceSamples,
        trackNumber: track,
        format
      };
    }
    function project(ctx, frames, anchor, firstFrame, frameBytes, drop) {
      const slotBytes = frameBytes + 3 + size(frameBytes + 4).length;
      const out = ctx.b;
      const groups = /* @__PURE__ */ new Map();
      for (const slot of ctx.slots) {
        if (slot.drop || slot.crc) continue;
        if (!groups.has(slot.cluster)) groups.set(slot.cluster, []);
        groups.get(slot.cluster).push(slot);
      }
      const assignments = /* @__PURE__ */ new Map();
      const capacity = (slot) => Math.max(0, Math.floor((slot.e.declaredDataEnd - slot.e.start - 2) / slotBytes));
      const fill = (slots, from, target, skip) => {
        let used2 = from;
        for (const slot of slots) {
          while (skip && used2 < target && anchor + (firstFrame + used2 + 1) * 32 < slot.pts - 200)
            used2++;
          let count = 0;
          while (used2 < target && count < capacity(slot) && anchor + (firstFrame + used2) * 32 < slot.end - 0.5) {
            used2++;
            count++;
          }
          assignments.set(slot, { first: used2 - count, count });
        }
        return used2;
      };
      let used = 0, incomplete = false;
      for (const slots of groups.values()) {
        const first = used;
        const end = slots[slots.length - 1].end;
        let target = first;
        while (target < frames.length && anchor + (firstFrame + target) * 32 < end - 0.5) target++;
        used = fill(slots, first, target, false);
        if (used < target) {
          used = first;
          for (const slot of slots) {
            const count = Math.min(capacity(slot), target - used);
            assignments.set(slot, { first: used, count });
            used += count;
          }
          if (used !== target) {
            if (!drop) incomplete = true;
            else fill(slots, first, target, true);
          }
        }
        used = target;
        for (const slot of slots) {
          const assignment = assignments.get(slot);
          for (let i = 0; i < assignment.count; i++) {
            const relative = Math.round(anchor + (firstFrame + assignment.first + i) * 32 - slot.clock);
            if (relative < -32768 || relative > 32767) throw Error("slot-timestamp");
            if (frames[assignment.first + i].length !== frameBytes) throw Error("ac3-frame-size");
          }
        }
      }
      if (!drop && (incomplete || used < frames.length)) {
        used = 0;
        for (const slots of groups.values()) {
          for (const slot of slots) {
            const count = Math.min(capacity(slot), frames.length - used);
            assignments.set(slot, { first: used, count });
            used += count;
          }
        }
        if (used !== frames.length) throw Error("slot-capacity");
        for (const slots of groups.values()) {
          for (const slot of slots) {
            const assignment = assignments.get(slot);
            for (let i = 0; i < assignment.count; i++) {
              const relative = Math.round(
                anchor + (firstFrame + assignment.first + i) * 32 - slot.clock
              );
              if (relative < -32768 || relative > 32767) throw Error("slot-timestamp");
              if (frames[assignment.first + i].length !== frameBytes) throw Error("ac3-frame-size");
            }
          }
        }
      }
      for (const slot of ctx.slots) {
        const e = slot.e;
        if (slot.drop || slot.crc) {
          voidPad(e.declaredDataEnd - e.start).copy(out, e.start);
          continue;
        }
        const assignment = assignments.get(slot), parts = [];
        for (let i = 0; i < assignment.count; i++) {
          const index = assignment.first + i, block = Buffer.alloc(4);
          block[0] = 128 | ctx.trackNumber;
          block.writeInt16BE(Math.round(anchor + (firstFrame + index) * 32 - slot.clock), 1);
          block[3] = 128;
          parts.push(Buffer.concat([Buffer.from([163]), size(frameBytes + 4), block, frames[index]]));
        }
        const payload = Buffer.concat(parts);
        const remaining = e.declaredDataEnd - e.start - payload.length;
        if (remaining < 2) throw Error("slot-overflow");
        Buffer.concat([payload, voidPad(remaining)]).copy(out, e.start);
      }
      return { out, used };
    }
    module2.exports = { parse, project, children, size, voidPad, flacSamples };
  }
});

// packages/smart-tv/converter/src/audioTranscodeSource.js
var require_audioTranscodeSource = __commonJS({
  "packages/smart-tv/converter/src/audioTranscodeSource.js"(exports2, module2) {
    "use strict";
    var media = require_bitmapSubtitles().matroska;
    var mkv2 = require_audioTranscodeMatroska();
    var INCOMPATIBLE_AUDIO = ["A_FLAC", "A_OPUS"];
    var AC3_RATES = [640, 576, 512, 448, 384, 320, 256, 224, 192];
    function ac3RateFor(blockBytes) {
      return AC3_RATES.find(function(rate) {
        var frame = rate * 4;
        return blockBytes - (1 + mkv2.size(frame + 4).length + 4 + frame) >= 2;
      });
    }
    function smallestBlock(b, start, trackNumber) {
      var cluster = media.readElement(b, start, b.length, true), smallest = 0;
      if (!cluster || cluster.id !== 524531317) return 0;
      for (var p = cluster.dataStart; p < Math.min(cluster.dataEnd, b.length); ) {
        var e = media.readElement(b, p, b.length, true);
        if (!e || e.truncated) break;
        if (e.id === 163 && b[e.dataStart] === (128 | trackNumber)) {
          var bytes = e.declaredDataEnd - e.start;
          if (!smallest || bytes < smallest) smallest = bytes;
        }
        p = e.declaredDataEnd;
      }
      return smallest;
    }
    function unsigned(b, e) {
      if (!e) return null;
      var n = 0;
      for (var p = e.dataStart; p < e.dataEnd; p++) n = n * 256 + b[p];
      return n;
    }
    function discardElement(header2, e) {
      mkv2.voidPad(e.declaredDataEnd - e.start).copy(header2, e.start);
    }
    function hideIncompatible(header2, entries, keepNumber) {
      entries.filter(function(e) {
        return e.id === 174;
      }).forEach(function(entry) {
        var fields = mkv2.children(header2, entry.dataStart, entry.dataEnd), codec = fields.find(function(e) {
          return e.id === 134;
        });
        var codecId = codec ? header2.toString("latin1", codec.dataStart, codec.dataEnd).replace(/\0+$/, "") : "";
        var number = unsigned(
          header2,
          fields.find(function(e) {
            return e.id === 215;
          })
        );
        if (number === keepNumber || INCOMPATIBLE_AUDIO.indexOf(codecId) < 0) return;
        var type = fields.find(function(e) {
          return e.id === 131;
        });
        header2.fill(0, type.dataStart, type.dataEnd);
        header2[type.dataEnd - 1] = 32;
        fields.filter(function(e) {
          return e.id === 134 || e.id === 25506;
        }).forEach(function(e) {
          discardElement(header2, e);
        });
      });
    }
    function prepareCompatible2(url, context2) {
      return __async(this, null, function* () {
        if (!/^https?:\/\//i.test(String(url || ""))) throw Error("source-url");
        var head = yield media.requestRange(url, 0, 2 * 1024 * 1024 - 1, 2 * 1024 * 1024, 0, context2);
        if (!head.totalSize) throw Error("source-size");
        var meta2 = media.parseHeader(head.buffer, head.totalSize);
        var audios = meta2.tracks.filter(function(t2) {
          return t2.type === 2;
        });
        var hidden = audios.filter(function(t2) {
          return INCOMPATIBLE_AUDIO.indexOf(t2.codecId) >= 0;
        });
        if (!hidden.length) throw Error("compatible-audio");
        if (hidden.length === audios.length) {
          var flacTrack = audios.find(function(t2) {
            return t2.codecId === "A_FLAC";
          });
          if (!flacTrack) return { convert: { unsupportedAudio: true } };
          return { convert: { trackNumber: flacTrack.number, trackIndex: audios.indexOf(flacTrack) } };
        }
        var b = head.buffer, eb = media.readElement(b, 0, b.length, false), segment = media.readElement(b, eb.declaredDataEnd, b.length, true), crcs = [], tracks = null;
        for (var p = segment.dataStart; p < b.length && !tracks; ) {
          var e = media.readElement(b, p, b.length, true);
          if (!e || e.truncated) break;
          if (e.id === 374648427) tracks = e;
          else if (e.id === 191) crcs.push(e);
          p = e.declaredDataEnd;
        }
        if (!tracks) throw Error("tracks");
        var header2 = Buffer.from(b.subarray(0, tracks.declaredDataEnd));
        var entries = mkv2.children(header2, tracks.dataStart, tracks.dataEnd);
        crcs.concat(
          entries.filter(function(e2) {
            return e2.id === 191;
          })
        ).forEach(function(e2) {
          discardElement(header2, e2);
        });
        hideIncompatible(header2, entries, 0);
        return { header: header2, meta: meta2, trackIndex: -1 };
      });
    }
    function prepare2(url, trackNumber, trackIndex, context2, hideOthers) {
      return __async(this, null, function* () {
        if (!/^https?:\/\//i.test(String(url || ""))) throw Error("source-url");
        function range(s, e, max) {
          return media.requestRange(url, s, e, max, 0, context2);
        }
        var head = yield range(0, 2 * 1024 * 1024 - 1, 2 * 1024 * 1024);
        if (!head.totalSize) throw Error("source-size");
        var meta2 = media.parseHeader(head.buffer, head.totalSize);
        if (meta2.timecodeScaleNs !== 1e6) throw Error("time-scale");
        var audios = meta2.tracks.filter(function(t2) {
          return t2.type === 2;
        });
        var selected = trackNumber > 0 ? audios.find(function(t2) {
          return t2.number === trackNumber;
        }) : audios[trackIndex];
        if (!selected || ["A_DTS", "A_TRUEHD", "A_FLAC"].indexOf(selected.codecId) < 0 || selected.number > 126 || selected.number < 1 || selected.compression.type !== "none")
          throw Error("track-format");
        var video = meta2.tracks.find(function(t2) {
          return t2.type === 1;
        });
        if (!video) throw Error("video-track");
        var cueProbe = yield range(
          meta2.cuesOffset,
          Math.min(meta2.totalSize - 1, meta2.cuesOffset + 65535),
          65536
        );
        var cueHeader = media.readElement(cueProbe.buffer, 0, cueProbe.buffer.length, true);
        if (!cueHeader || cueHeader.id !== 475249515 || !cueHeader.totalSize || cueHeader.totalSize > 8 * 1024 * 1024)
          throw Error("cue-size");
        var cueBuffer = cueProbe.buffer.length >= cueHeader.totalSize ? cueProbe.buffer : (yield range(meta2.cuesOffset, meta2.cuesOffset + cueHeader.totalSize - 1, 8 * 1024 * 1024)).buffer;
        var cues2 = media.parseCues(cueBuffer, meta2.timecodeScaleNs).filter(function(c) {
          return c.track === video.number;
        });
        cues2 = cues2.filter(function(c, i2, a) {
          return i2 === 0 || c.clusterPosition !== a[i2 - 1].clusterPosition;
        }).map(function(c) {
          return { timeMs: c.timeMs, start: meta2.segmentDataStart + c.clusterPosition };
        });
        if (!cues2.length || cues2[0].timeMs > 100 || cues2[0].start > head.buffer.length)
          throw Error("first-cue");
        for (var i = 1; i < cues2.length; i++)
          if (cues2[i].start <= cues2[i - 1].start) throw Error("cue-order");
        var header2 = Buffer.from(head.buffer.subarray(0, cues2[0].start));
        var eb = media.readElement(header2, 0, header2.length, false), segment = media.readElement(header2, eb.declaredDataEnd, header2.length, true);
        var parents = mkv2.children(header2, segment.dataStart, header2.length), tracks = parents.find(function(e) {
          return e.id === 374648427;
        });
        if (!tracks) throw Error("tracks");
        function discard(e) {
          mkv2.voidPad(e.declaredDataEnd - e.start).copy(header2, e.start);
        }
        parents.filter(function(e) {
          return e.id === 191;
        }).forEach(discard);
        var entries = mkv2.children(header2, tracks.dataStart, tracks.dataEnd);
        entries.filter(function(e) {
          return e.id === 191;
        }).forEach(discard);
        var flac = selected.codecId === "A_FLAC";
        var found = false, downmix = false, channelCount = 0, sampleRate = 48e3, codecPrivate = null;
        entries.filter(function(e) {
          return e.id === 174;
        }).forEach(function(entry) {
          var fields = mkv2.children(header2, entry.dataStart, entry.dataEnd);
          if (unsigned(
            header2,
            fields.find(function(e) {
              return e.id === 215;
            })
          ) !== selected.number)
            return;
          if (fields.some(function(e) {
            return e.id === 28032;
          }))
            throw Error("encoded-track");
          var codec = fields.find(function(e) {
            return e.id === 134;
          }), audio = fields.find(function(e) {
            return e.id === 225;
          });
          var codecLength = selected.codecId === "A_TRUEHD" ? 8 : flac ? 6 : 5;
          if (!codec || codec.dataEnd - codec.dataStart !== codecLength || !audio)
            throw Error("track-header");
          var audioFields = mkv2.children(header2, audio.dataStart, audio.dataEnd), sample = audioFields.find(function(e) {
            return e.id === 181;
          }), channels = unsigned(
            header2,
            audioFields.find(function(e) {
              return e.id === 159;
            })
          );
          var rate = sample && (sample.dataEnd - sample.dataStart === 4 ? header2.readFloatBE(sample.dataStart) : sample.dataEnd - sample.dataStart === 8 ? header2.readDoubleBE(sample.dataStart) : 0);
          if ((flac ? [44100, 48e3, 88200, 96e3].indexOf(rate) < 0 : rate !== 48e3) || !channels || channels > (flac ? 6 : 8))
            throw Error("audio-layout");
          channelCount = channels;
          sampleRate = rate;
          if (rate !== 48e3) {
            if (sample.dataEnd - sample.dataStart === 4) header2.writeFloatBE(48e3, sample.dataStart);
            else header2.writeDoubleBE(48e3, sample.dataStart);
          }
          if (flac) {
            var setup = fields.find(function(e) {
              return e.id === 25506;
            });
            if (!setup || header2.toString("latin1", setup.dataStart, setup.dataStart + 4) !== "fLaC")
              throw Error("flac-setup");
            codecPrivate = Buffer.from(header2.subarray(setup.dataStart, setup.dataEnd));
          }
          downmix = channels > 6;
          if (downmix) {
            var channelField = audioFields.find(function(e) {
              return e.id === 159;
            });
            header2.fill(0, channelField.dataStart, channelField.dataEnd);
            header2[channelField.dataEnd - 1] = 6;
          }
          if (codecLength === 6) {
            var width = codec.dataStart - codec.start - 1;
            mkv2.size(5, width + 1).copy(header2, codec.start + 1);
            header2.write("A_AC3", codec.start + 2 + width);
          } else header2.write("A_AC3", codec.dataStart);
          if (codecLength > 6) {
            mkv2.size(5, codec.dataStart - codec.start - 1).copy(header2, codec.start + 1);
            mkv2.voidPad(codecLength - 5).copy(header2, codec.dataStart + 5);
          }
          fields.filter(function(e) {
            return [25506, 191, 2352003].indexOf(e.id) >= 0;
          }).forEach(discard);
          audioFields.filter(function(e) {
            return e.id === 25188 || e.id === 30901 || e.id === 191;
          }).forEach(discard);
          found = true;
        });
        if (!found) throw Error("track-header");
        if (hideOthers) hideIncompatible(header2, entries, selected.number);
        var bitrate = 640;
        if (flac) bitrate = channelCount > 2 ? 448 : 256;
        else if (selected.codecId === "A_DTS") {
          var block = smallestBlock(head.buffer, cues2[0].start, selected.number);
          bitrate = block ? ac3RateFor(block) : 640;
          if (!bitrate) throw Error("slot-capacity");
        }
        return {
          header: header2,
          cues: cues2,
          meta: meta2,
          trackNumber: selected.number,
          trackIndex: audios.indexOf(selected),
          downmix,
          format: selected.codecId === "A_TRUEHD" ? "truehd" : flac ? "flac" : "dts",
          bitrate,
          sampleRate,
          codecPrivate
        };
      });
    }
    module2.exports = { prepare: prepare2, prepareCompatible: prepareCompatible2, ac3RateFor };
  }
});

// packages/smart-tv/converter/src/audioTranscodeUnits.js
var require_audioTranscodeUnits = __commonJS({
  "packages/smart-tv/converter/src/audioTranscodeUnits.js"(exports2, module2) {
    "use strict";
    var media = require_bitmapSubtitles().matroska;
    var LIMIT = 8 * 1024 * 1024;
    function createUnits2(cues2, cuesOffset, fetchRange2) {
      const cache = /* @__PURE__ */ new Map();
      function at(position, ctx) {
        return __async(this, null, function* () {
          var _a, _b;
          if (ctx.cancelled) throw Error("cancelled");
          if (position >= cuesOffset) return null;
          let index = 0;
          for (let i = 0; i < cues2.length && cues2[i].start <= position; i++) index = i;
          const cue = cues2[index], end = (_b = (_a = cues2[index + 1]) == null ? void 0 : _a.start) != null ? _b : cuesOffset;
          if (end - cue.start <= LIMIT) return { start: cue.start, end, timeMs: cue.timeMs };
          let start = cue.start;
          while (start < end) {
            if (ctx.cancelled) throw Error("cancelled");
            let unit = cache.get(start);
            if (!unit) {
              const probe = (yield fetchRange2(start, Math.min(end - 1, start + 65535), ctx)).buffer;
              const cluster = media.readElement(probe, 0, probe.length, true);
              if (!cluster || cluster.id !== 524531317 || !cluster.totalSize)
                throw Error("cluster-header");
              let next = start + cluster.totalSize;
              if (cluster.totalSize > LIMIT) throw Error("cluster-limit");
              if (next > end) throw Error("cluster-boundary");
              let p = cluster.dataStart, timeMs = null;
              while (p < cluster.dataEnd) {
                const child = media.readElement(probe, p, cluster.dataEnd, true);
                if (!child) break;
                if (child.id === 231 && !child.truncated) {
                  timeMs = 0;
                  for (let j = child.dataStart; j < child.dataEnd; j++) timeMs = timeMs * 256 + probe[j];
                  break;
                }
                p = child.declaredDataEnd;
              }
              if (timeMs === null) throw Error("cluster-timecode");
              let elements = 0;
              while (next < end) {
                if (++elements > 1024 || ctx.cancelled)
                  throw Error(ctx.cancelled ? "cancelled" : "element-budget");
                const bytes = (yield fetchRange2(next, Math.min(end - 1, next + 15), ctx)).buffer;
                const element = media.readElement(bytes, 0, bytes.length, true);
                if (!element || !element.totalSize) throw Error("cluster-header");
                if (element.id === 524531317) break;
                next += element.totalSize;
                if (next > end) throw Error("cluster-boundary");
                if (next - start > LIMIT) throw Error("cluster-limit");
              }
              unit = { start, end: next, timeMs };
              if (ctx.cancelled) throw Error("cancelled");
              cache.set(start, unit);
              while (cache.size > 64) cache.delete(cache.keys().next().value);
            }
            if (position < unit.end) return unit;
            start = unit.end;
          }
          throw Error("cluster-boundary");
        });
      }
      return { at };
    }
    module2.exports = { createUnits: createUnits2 };
  }
});

// packages/smart-tv/converter/src/audioTranscodeClock.js
var require_audioTranscodeClock = __commonJS({
  "packages/smart-tv/converter/src/audioTranscodeClock.js"(exports2, module2) {
    "use strict";
    var SAMPLES_PER_MS = 48;
    var ANCHOR_MS = 25;
    var TOLERANCE_MS = 100;
    var LOOKAHEAD = 2;
    var usable = (ctx) => Boolean(ctx && ctx.input.length && Number.isSafeInteger(ctx.sourceSamples));
    function reconcileDtsClock2(s, index, ctx, load) {
      return __async(this, null, function* () {
        if (ctx.clockReady) return;
        if (!Number.isSafeInteger(ctx.sourceSamples) || ctx.sourceSamples <= 0)
          throw Error("audio-sample-count");
        const check = () => {
          if (s.cancelled) throw Error("cancelled");
          if (s.error) throw Error(s.error);
        };
        if (s.dtsAnchor === null) {
          s.dtsAnchor = ctx.first;
          const n1 = yield load(index + 1);
          check();
          if (usable(n1)) {
            const implied1 = n1.first - ctx.sourceSamples / SAMPLES_PER_MS;
            if (Math.abs(implied1 - ctx.first) > ANCHOR_MS) {
              const n2 = yield load(index + 2);
              check();
              if (usable(n2)) {
                const implied2 = n2.first - (ctx.sourceSamples + n1.sourceSamples) / SAMPLES_PER_MS;
                if (Math.abs(implied2 - implied1) <= ANCHOR_MS) {
                  s.dtsAnchor = implied1;
                  s.clockCorrections++;
                }
              }
            }
          }
        }
        const first = s.dtsAnchor + s.dtsSamples / SAMPLES_PER_MS;
        const last = s.dtsAnchor + (s.dtsSamples + ctx.sourceSamples) / SAMPLES_PER_MS;
        const deviation = Math.abs(ctx.first - first);
        if (s.dtsSamples > 0 && deviation > ANCHOR_MS) {
          if (deviation > TOLERANCE_MS) {
            let predicted = last, confirmed = false;
            for (let ahead = 1; ahead <= LOOKAHEAD; ahead++) {
              const next = yield load(index + ahead);
              check();
              if (!next) break;
              if (!next.input.length) continue;
              if (Math.abs(next.first - predicted) <= ANCHOR_MS) {
                confirmed = true;
                break;
              }
              if (!Number.isSafeInteger(next.sourceSamples) || next.sourceSamples <= 0)
                throw Error("audio-sample-count");
              predicted += next.sourceSamples / SAMPLES_PER_MS;
            }
            if (!confirmed) throw Error("audio-discontinuity");
          }
          s.clockCorrections++;
        }
        let consumed = 0;
        for (const slot of ctx.slots) {
          if (slot.crc || slot.drop) continue;
          slot.pts = s.dtsAnchor + (s.dtsSamples + consumed) / SAMPLES_PER_MS;
          consumed += slot.sampleCount;
          slot.end = s.dtsAnchor + (s.dtsSamples + consumed) / SAMPLES_PER_MS;
        }
        if (consumed !== ctx.sourceSamples) throw Error("audio-sample-count");
        ctx.first = first;
        ctx.last = last;
        ctx.clockReady = true;
        s.dtsSamples += ctx.sourceSamples;
      });
    }
    module2.exports = { reconcileDtsClock: reconcileDtsClock2 };
  }
});

// packages/smart-tv/converter/src/audioTranscode.js
var parseUrl = require("url").parse;
var fs = require("fs");
var path = require("path");
var crypto = require("crypto");
var root = path.resolve(__dirname, "../runtime/dts");
var t = require_bitmapSubtitles().matroska;
var mkv = require_audioTranscodeMatroska();
var prepare = require_audioTranscodeSource().prepare;
var prepareCompatible = require_audioTranscodeSource().prepareCompatible;
var createUnits = require_audioTranscodeUnits().createUnits;
var reconcileDtsClock = require_audioTranscodeClock().reconcileDtsClock;
var source = null;
var meta = null;
var header = null;
var cues = [];
var units = null;
var sessionId = "";
var requestContext = null;
var creation = 0;
var waiters = /* @__PURE__ */ new Set();
var generation = 0;
var session = null;
var playhead = 0;
var wake = () => {
  for (const f of waiters) f();
  waiters.clear();
};
var wait = () => new Promise((r) => {
  waiters.add(r);
  setTimeout(() => {
    waiters.delete(r);
    r();
  }, 250);
});
var fetchRange = (start, end, ctx) => t.requestRange(source.url, start, end, 8 * 1024 * 1024, 0, ctx || requestContext);
function unitFor(s, index) {
  return __async(this, null, function* () {
    if (s.units.has(index)) return s.units.get(index);
    if (index === 0) return null;
    const previous = yield unitFor(s, index - 1);
    if (!previous || previous.end >= meta.cuesOffset) return null;
    if (!s.unitLoads.has(index))
      s.unitLoads.set(
        index,
        units.at(previous.end, s.requestContext).then((unit) => {
          if (s.cancelled) throw Error("cancelled");
          s.units.set(index, unit);
          return unit;
        })
      );
    return s.unitLoads.get(index);
  });
}
function evict(s) {
  for (const key of s.cache.keys()) {
    if (!s.pinned.has(key)) {
      s.cache.delete(key);
      return true;
    }
  }
  return false;
}
function context(s, index) {
  return __async(this, null, function* () {
    if (s.contexts.has(index)) return s.contexts.get(index);
    const unit = yield unitFor(s, index);
    if (!unit) return null;
    if (s.contexts.has(index)) return s.contexts.get(index);
    const end = unit.end - 1;
    const bytes = unit.end - unit.start;
    while (Array.from(s.contexts.values()).reduce((n, c) => n + c.bytes, 0) + Array.from(s.cache.values()).reduce((n, b) => n + b.length, 0) + bytes > 24 * 1024 * 1024 && evict(s)) ;
    if (Array.from(s.contexts.values()).reduce((n, c) => n + c.bytes, 0) + Array.from(s.cache.values()).reduce((n, b) => n + b.length, 0) + bytes > 24 * 1024 * 1024)
      throw Error("buffer-budget");
    const promise = fetchRange(unit.start, end, s.requestContext).then(
      (r) => mkv.parse(r.buffer, unit.start, s.trackNumber, source.format, source.sampleRate)
    );
    promise.bytes = bytes;
    s.contexts.set(index, promise);
    return promise;
  });
}
function createGeneration(unit) {
  if (session) {
    session.cancelled = true;
    t.cancelRequestContext(session.requestContext);
  }
  playhead = unit.timeMs / 1e3;
  session = {
    requestContext: { cancelled: false, requests: /* @__PURE__ */ new Set() },
    g: ++generation,
    index: 0,
    nextInput: 0,
    units: /* @__PURE__ */ new Map([[0, unit]]),
    unitLoads: /* @__PURE__ */ new Map(),
    contexts: /* @__PURE__ */ new Map(),
    raw: [],
    rawCursor: 0,
    frames: [],
    partial: Buffer.alloc(0),
    frameIndex: 0,
    wanted: 0,
    anchor: null,
    cancelled: false,
    inputBytes: 0,
    outputBytes: 0,
    processed: 0,
    cache: /* @__PURE__ */ new Map(),
    pinned: /* @__PURE__ */ new Set(),
    error: null,
    conversions: /* @__PURE__ */ new Map(),
    expectedPts: null,
    dtsAnchor: null,
    dtsSamples: 0,
    clockCorrections: 0,
    trackNumber: source.trackNumber
  };
  wake();
  return session;
}
function input(s) {
  return __async(this, null, function* () {
    while (!s.cancelled) {
      if (s.raw.length) {
        const out = Buffer.alloc(262144);
        let used = 0;
        while (s.raw.length && used < 262144) {
          const b = s.raw[0], n = Math.min(262144 - used, b.length - s.rawCursor);
          b.copy(out, used, s.rawCursor, s.rawCursor + n);
          s.rawCursor += n;
          used += n;
          if (s.rawCursor === b.length) {
            s.raw.shift();
            s.rawCursor = 0;
          }
        }
        s.inputBytes += used;
        return out.subarray(0, used);
      }
      if (s.nextInput > s.index + 2 && !(s.wanted > s.frames.length)) {
        yield wait();
        continue;
      }
      const inputIndex = s.nextInput++;
      const ctx = yield context(s, inputIndex);
      if (s.cancelled) throw Error("cancelled");
      if (!ctx) return Buffer.alloc(0);
      if (source.format === "dts") {
        yield reconcileDtsClock(s, inputIndex, ctx, (i) => context(s, i));
        wake();
      } else if (s.expectedPts !== null && Math.abs(ctx.first - s.expectedPts) > 25)
        throw Error("audio-discontinuity");
      s.expectedPts = ctx.last;
      if (s.anchor === null && source.format === "truehd") {
        const major = ctx.input.findIndex((b) => b.length >= 8 && b.readUInt32BE(4) === 4168249274);
        if (major < 0) throw Error("truehd-sync");
        s.anchor = ctx.inputPts[major];
        s.raw = ctx.input.slice(major);
      } else {
        s.raw = s.anchor === null && source.codecPrivate ? [source.codecPrivate].concat(ctx.input) : ctx.input.slice();
        if (s.anchor === null) s.anchor = ctx.first;
      }
    }
    throw Error("cancelled");
  });
}
function buildConverted(s, index) {
  return __async(this, null, function* () {
    if (s.cache.has(index)) return s.cache.get(index);
    if (index !== s.index) throw Error("noncontiguous");
    const unit = yield unitFor(s, index);
    if (!unit) throw Error("cluster-boundary");
    while (!s.cancelled && source.ahead !== null && unit.timeMs / 1e3 > playhead + source.ahead)
      yield wait();
    const ctx = yield context(s, index);
    while (!s.cancelled) {
      if (s.error) throw Error(s.error);
      if (source.format === "dts" && !ctx.clockReady) {
        yield wait();
        continue;
      }
      if (s.anchor !== null) {
        const wanted = Math.max(0, Math.ceil((ctx.last - s.anchor - 0.5) / 32) - s.frameIndex);
        if (wanted * source.frameBytes > 8 * 1024 * 1024) throw Error("frame-budget");
        s.wanted = wanted;
        if (s.frames.length >= wanted) {
          const converted2 = mkv.project(
            ctx,
            s.frames.slice(0, wanted),
            s.anchor,
            s.frameIndex,
            source.frameBytes,
            source.format === "flac"
          );
          if (converted2.used !== wanted) throw Error("slot-capacity");
          s.frames.splice(0, converted2.used);
          s.frameIndex += converted2.used;
          s.wanted = 0;
          s.cache.set(index, converted2.out);
          while (s.cache.size > 2 && evict(s)) ;
          s.contexts.delete(index);
          s.unitLoads.delete(index);
          if (index >= 4) s.units.delete(index - 4);
          s.processed++;
          s.index++;
          wake();
          return converted2.out;
        }
      }
      yield wait();
    }
    throw Error("cancelled");
  });
}
function converted(s, index) {
  if (s.cache.has(index)) return Promise.resolve(s.cache.get(index));
  if (s.conversions.has(index)) return s.conversions.get(index);
  const cleanup = () => {
    s.conversions.delete(index);
  };
  const promise = buildConverted(s, index).then(
    (result) => {
      cleanup();
      return result;
    },
    (error) => {
      cleanup();
      throw error;
    }
  );
  s.conversions.set(index, promise);
  return promise;
}
function cors(res) {
  res.setHeader("Access-Control-Allow-Origin", "*");
}
function handleRequest(req, res) {
  return __async(this, null, function* () {
    var _a, _b, _c, _d;
    let operationSession = session;
    cors(res);
    const u = parseUrl(req.url, true);
    u.pathname = String(u.pathname || "").replace("/audio-transcode/" + sessionId, "");
    try {
      if (req.method === "OPTIONS") {
        res.writeHead(204, {
          "Access-Control-Allow-Methods": "GET,POST,OPTIONS",
          "Access-Control-Allow-Headers": "Content-Type"
        });
        return res.end();
      }
      if (u.pathname === "/control") {
        const current = Number(u.query.time);
        if (Number.isFinite(current) && current >= 0) playhead = current;
        wake();
        res.setHeader("Content-Type", "application/json");
        return res.end(
          JSON.stringify(
            session ? {
              g: session.g,
              error: session.error,
              processed: session.processed,
              inputBytes: session.inputBytes,
              outputBytes: session.outputBytes,
              frames: session.frames.length,
              contexts: session.contexts.size,
              clockCorrections: session.clockCorrections
            } : { g: 0 }
          )
        );
      }
      if (u.pathname === "/prepare") {
        const time = Number(u.query.time);
        if (!Number.isFinite(time) || time < 0) throw Error("prepare-time");
        let cue = 0;
        for (let i = 0; i < cues.length && cues[i].timeMs <= time * 1e3; i++) cue = i;
        const ctx = requestContext;
        const unit = yield units.at(cues[cue].start, ctx);
        if (ctx.cancelled || requestContext !== ctx) throw Error("cancelled");
        const s2 = createGeneration(unit);
        operationSession = s2;
        s2.pinned.add(0);
        yield converted(s2, 0);
        if (yield unitFor(s2, 1)) {
          s2.pinned.add(1);
          yield converted(s2, 1);
        }
        res.setHeader("Content-Type", "application/json");
        return res.end(JSON.stringify({ g: s2.g }));
      }
      if (u.pathname === "/input") {
        const s2 = session;
        if (!s2 || s2.g !== Number(u.query.g)) throw Error("cancelled");
        const b = yield input(s2);
        res.writeHead(b.length ? 200 : 204);
        return res.end(b);
      }
      if (u.pathname === "/output") {
        const s2 = session;
        if (!s2 || s2.g !== Number(u.query.g)) throw Error("cancelled");
        let bytes = 0, parts = [];
        let ended = false;
        yield new Promise((resolve, reject) => {
          const cleanup = () => {
            req.removeListener("data", onData);
            req.removeListener("end", onEnd);
            req.removeListener("error", onError);
            req.removeListener("close", onClose);
          };
          const onData = (b2) => {
            bytes += b2.length;
            if (bytes > 65536) {
              const limitError = new Error("Payload too large");
              cleanup();
              req.destroy();
              reject(limitError);
              return;
            }
            parts.push(b2);
          };
          const onEnd = () => {
            ended = true;
            cleanup();
            resolve();
          };
          const onError = (error) => {
            cleanup();
            reject(error);
          };
          const onClose = () => {
            if (ended) return;
            cleanup();
            reject(new Error("cancelled"));
          };
          req.on("data", onData);
          req.on("end", onEnd);
          req.on("error", onError);
          req.on("close", onClose);
        });
        while (!s2.cancelled && s2.frames.length > Math.max(96, s2.wanted)) yield wait();
        if (s2.cancelled) throw Error("cancelled");
        const b = Buffer.concat([s2.partial].concat(parts));
        let p = 0;
        const frameBytes = source.frameBytes;
        while (p + frameBytes <= b.length) {
          if (b[p] !== 11 || b[p + 1] !== 119) throw Error("ac3-sync");
          s2.frames.push(Buffer.from(b.subarray(p, p + frameBytes)));
          p += frameBytes;
        }
        s2.partial = Buffer.from(b.subarray(p));
        s2.outputBytes += bytes;
        wake();
        return res.end("ok");
      }
      if (u.pathname !== "/media.mkv") {
        res.writeHead(404);
        return res.end();
      }
      const r = /^bytes=(\d*)-(\d*)$/.exec(req.headers.range || "bytes=0-");
      if (!r) throw Error("range");
      let pos = r[1] ? Number(r[1]) : meta.totalSize - Number(r[2]), end = r[1] && r[2] ? Number(r[2]) : meta.totalSize - 1;
      if (pos < 0 || pos > end || end >= meta.totalSize) throw Error("range");
      const start = pos;
      res.writeHead(206, {
        "Content-Type": "video/x-matroska",
        "Accept-Ranges": "bytes",
        "Content-Range": `bytes ${pos}-${end}/${meta.totalSize}`,
        "Content-Length": end - pos + 1
      });
      if (req.method === "HEAD") return res.end();
      let closed = false;
      res.on("close", () => {
        closed = true;
      });
      const write = (b) => __async(null, null, function* () {
        if (closed) return;
        if (!res.write(b))
          yield new Promise((r2) => {
            const done = () => {
              res.removeListener("drain", done);
              res.removeListener("close", done);
              r2();
            };
            res.once("drain", done);
            res.once("close", done);
          });
      });
      if (pos < header.length) {
        let stop2 = Math.min(header.length, end + 1);
        yield write(header.subarray(pos, stop2));
        pos = stop2;
      }
      if (source.passthrough) {
        let next = pos <= end ? fetchRange(pos, Math.min(end, pos + 8388607)) : null;
        while (next && !closed) {
          const b = (yield next).buffer;
          pos += b.length;
          next = pos <= end && b.length ? fetchRange(pos, Math.min(end, pos + 8388607)) : null;
          yield write(b);
        }
        if (next) next.catch(() => {
        });
        return res.end();
      }
      if (pos >= meta.cuesOffset) {
        while (pos <= end && !closed) {
          const stop2 = Math.min(end, pos + 1048575), b = (yield fetchRange(pos, stop2)).buffer;
          yield write(b);
          pos += b.length;
        }
        return res.end();
      }
      let s = session;
      let index = s ? (_b = (_a = Array.from(s.units).find((pair) => pos >= pair[1].start && pos < pair[1].end)) == null ? void 0 : _a[0]) != null ? _b : -1 : -1;
      if (!s || s.cancelled || index < 0 || !s.cache.has(index) && s.index !== index) {
        const ctx = requestContext, resolver = units;
        const unit = yield resolver.at(pos, ctx);
        if (ctx.cancelled || requestContext !== ctx) throw Error("cancelled");
        const holdUntil = Date.now() + 2e4;
        while (!closed && session && !session.cancelled && session.pinned.size && Date.now() < holdUntil)
          yield wait();
        if (closed) return res.end();
        s = session;
        index = s ? (_d = (_c = Array.from(s.units).find((pair) => pos >= pair[1].start && pos < pair[1].end)) == null ? void 0 : _c[0]) != null ? _d : -1 : -1;
        if (!s || s.cancelled || index < 0 || !s.cache.has(index) && s.index !== index) {
          s = createGeneration(unit);
          index = 0;
        }
      }
      operationSession = s;
      while (pos <= end && !closed && pos < meta.cuesOffset) {
        const b = yield converted(s, index);
        for (const pinned of Array.from(s.pinned)) if (pinned <= index) s.pinned.delete(pinned);
        if (closed) break;
        const offset = pos - s.units.get(index).start;
        if (offset < 0 || offset > b.length) throw Error("offset");
        const len = Math.min(b.length - offset, end - pos + 1);
        yield write(b.subarray(offset, offset + len));
        pos += len;
        index++;
      }
      if (pos <= end && !closed) {
        while (pos <= end && !closed) {
          const stop2 = Math.min(end, pos + 1048575), b = (yield fetchRange(pos, stop2)).buffer;
          yield write(b);
          pos += b.length;
        }
      }
      res.end();
    } catch (e) {
      if (session && session === operationSession && !session.cancelled && e.code !== "REQUEST_SUPERSEDED" && // Werk: indexOf, as Array#includes does not exist on Tizen 5's Node 4.
      ["cancelled", "noncontiguous"].indexOf(e.message) < 0) {
        session.error = e.message;
        wake();
      }
      const superseded = e.code === "REQUEST_SUPERSEDED" || e.message === "cancelled" || Boolean(operationSession && operationSession.cancelled);
      if (!res.headersSent) res.writeHead(superseded ? 409 : 500);
      res.end();
    }
  });
}
function stop(id) {
  if (id && id !== sessionId) return false;
  creation++;
  if (session) {
    session.cancelled = true;
    t.cancelRequestContext(session.requestContext);
  }
  session = null;
  if (requestContext) t.cancelRequestContext(requestContext);
  requestContext = null;
  wake();
  source = null;
  meta = null;
  header = null;
  cues = [];
  units = null;
  sessionId = "";
  return true;
}
function createSession(options) {
  return __async(this, null, function* () {
    stop();
    const token = creation, ctx = { cancelled: false, requests: /* @__PURE__ */ new Set() };
    requestContext = ctx;
    const deadline = setTimeout(() => t.cancelRequestContext(ctx), 25e3);
    let prepared;
    try {
      prepared = options.compatible ? yield prepareCompatible(options.url, ctx) : yield prepare(
        options.url,
        Number(options.trackNumber),
        Number(options.trackIndex),
        ctx,
        Boolean(options.hideIncompatible)
      );
    } finally {
      clearTimeout(deadline);
    }
    if (token !== creation || ctx.cancelled) throw Error("cancelled");
    if (prepared.convert) return prepared.convert;
    const ahead = Number(options.ahead);
    source = {
      url: options.url,
      passthrough: Boolean(options.compatible),
      trackNumber: prepared.trackNumber,
      format: prepared.format,
      frameBytes: (prepared.bitrate || 640) * 4,
      sampleRate: prepared.sampleRate || 48e3,
      codecPrivate: prepared.codecPrivate || null,
      ahead: Number.isFinite(ahead) ? ahead >= 8 && ahead <= 120 ? ahead : 8 : null
    };
    meta = prepared.meta;
    header = prepared.header;
    cues = prepared.cues || [];
    units = cues.length ? createUnits(cues, meta.cuesOffset, fetchRange) : null;
    sessionId = crypto.randomBytes(16).toString("hex");
    playhead = 0;
    return {
      id: sessionId,
      path: "/audio-transcode/" + sessionId,
      trackIndex: prepared.trackIndex,
      downmix: prepared.downmix,
      format: prepared.format,
      bitrate: prepared.bitrate
    };
  });
}
function handle(req, res) {
  const pathname = String(req.url || "").split("?")[0];
  if (/^\/audio-transcode\/assets\/(ffmpeg-core\.js|ffmpeg-core\.wasm|worker\.js)$/.test(pathname)) {
    cors(res);
    const name = pathname.split("/").pop();
    res.setHeader(
      "Content-Type",
      name.endsWith(".wasm") ? "application/wasm" : "application/javascript"
    );
    const stream = fs.createReadStream(path.join(root, name));
    stream.on("error", () => {
      if (!res.headersSent) {
        res.statusCode = 404;
      }
      res.end();
    });
    res.on("close", () => {
      if (typeof stream.destroy === "function") {
        stream.destroy();
      }
    });
    stream.pipe(res);
    return true;
  }
  if (!pathname.startsWith("/audio-transcode/")) return false;
  if (!sessionId || !pathname.startsWith("/audio-transcode/" + sessionId + "/")) {
    res.statusCode = 404;
    res.end();
    return true;
  }
  void handleRequest(req, res);
  return true;
}
module.exports = { createSession, stop, handle };
