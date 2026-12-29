import { readFile } from "node:fs/promises";
import { createServer } from "node:http";

const chapter = await readFile(
  new URL("../fixtures/reader/chapter.json", import.meta.url),
  "utf8",
);
const image = await readFile(
  new URL("../fixtures/reader/page-001.svg", import.meta.url),
);
const chapterId = "100002-chapter-001";
const imageIds = new Set(
  [1, 2, 3].map(
    (page) => `reader-100002-chapter-001-page-${String(page).padStart(3, "0")}`,
  ),
);
const port = Number(process.env.PORT ?? 18080);

const server = createServer((request, response) => {
  const url = new URL(request.url ?? "/", "http://127.0.0.1");
  if (request.method === "GET" && url.pathname === "/api/chapter") {
    if (url.searchParams.get("id") !== chapterId) {
      send(response, 404, "text/plain; charset=utf-8", "Unknown chapter");
      return;
    }
    send(response, 200, "application/json", chapter);
    return;
  }
  if (request.method === "GET" && url.pathname === "/api/image") {
    if (!imageIds.has(url.searchParams.get("id") ?? "")) {
      send(response, 404, "text/plain; charset=utf-8", "Unknown image");
      return;
    }
    send(response, 200, "image/svg+xml", image);
    return;
  }
  send(response, 404, "text/plain; charset=utf-8", "Unknown endpoint");
});

function send(response, status, contentType, body) {
  response.writeHead(status, {
    "Content-Type": contentType,
    "Content-Length": Buffer.byteLength(body),
    "Cache-Control": "no-store",
    Connection: "close",
  });
  response.end(body);
}

server.listen(port, "127.0.0.1", () => {
  console.log(`Reader fixture server: http://127.0.0.1:${port}/api`);
});

process.on("SIGINT", () => server.close());
