import { fork } from "node:child_process";
import { createServer, type Server } from "node:http";
import { extname, join } from "node:path";

export const ROOT = join(import.meta.dirname, "../..");
export const PAGE = "/tests/visual/page/index.html";
export const CATALOG_PAGE = "/tests/visual/page/catalog.html";

const CONTENT_TYPES = new Map([
	[".html", "text/html"],
	[".js", "text/javascript"],
	[".css", "text/css"],
]);

/** Each built file by the path a page asks for it at. */
export type BuiltFiles = ReadonlyMap<string, string | Uint8Array>;

/** Serves the run's pages from memory, built as the macOS release builds the
 *  app (`page-build.ts`). */
export async function serve(): Promise<Server> {
	const files = await buildPages();
	const server = createServer((request, response) => {
		const path = request.url ?? "/";
		const content = files.get(path);
		if (content === undefined) {
			response.writeHead(404).end();
			return;
		}

		const type = CONTENT_TYPES.get(extname(path));
		response
			.writeHead(200, {
				"Content-Type": type ?? "application/octet-stream",
				"Cache-Control": "max-age=3600",
			})
			.end(content);
	});

	return new Promise((resolve) => {
		server.listen(0, "127.0.0.1", () => resolve(server));
	});
}

export function origin(server: Server): string {
	const address = server.address();
	if (address === null || typeof address === "string") {
		throw new Error("the page server is not listening on a port");
	}

	return `http://127.0.0.1:${address.port}`;
}

function buildPages(): Promise<BuiltFiles> {
	const pages = [PAGE, CATALOG_PAGE].map((page) => join(ROOT, page));
	const build = fork(join(import.meta.dirname, "page-build.ts"), pages, {
		cwd: ROOT,
		env: {
			...process.env,
			NODE_ENV: "production",
			TAURI_ENV_PLATFORM: "darwin",
			VITEST: undefined,
		},
		serialization: "advanced",
	});

	return new Promise((resolve, reject) => {
		build.once("message", (files) => resolve(files as BuiltFiles));
		build.once("error", reject);
		build.once("exit", (code) =>
			reject(new Error(`the page build ended with ${code} and no pages`)),
		);
	});
}
