import type { Readable } from "node:stream";

/**
 * Hands over each line the stream ends with a newline. `node:readline` also ends
 * a line at U+2028 and U+2029, which JSON carries unescaped inside a string.
 */
export function readWholeLines(
	stream: Readable,
	handle: (line: string) => void,
): void {
	let unfinished = "";

	stream.setEncoding("utf8");
	stream.on("data", (chunk: string) => {
		const lines = `${unfinished}${chunk}`.split("\n");
		unfinished = lines.pop() ?? "";

		for (const line of lines) {
			handle(line);
		}
	});
}
