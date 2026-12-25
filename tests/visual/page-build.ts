/**
 * Builds each page named on the command line as the macOS release builds the
 * app, and sends the files to the process that forked this one. It is a process
 * of its own because Vite and its plugins read what they build for from the
 * environment, and vitest's asks them for a test build.
 */
import { build } from "vite";
import type { BuiltFiles } from "./server.js";

async function buildPage(input: string): Promise<BuiltFiles> {
	const built = await build({
		logLevel: "error",
		build: { write: false, rolldownOptions: { input } },
	});
	if (!("output" in built)) throw new Error(`${input} did not build once`);

	return new Map(
		built.output.map((file) => [
			`/${file.fileName}`,
			file.type === "chunk" ? file.code : file.source,
		]),
	);
}

const pages = await Promise.all(process.argv.slice(2).map(buildPage));
process.send?.(new Map(pages.flatMap((files) => Array.from(files))));
