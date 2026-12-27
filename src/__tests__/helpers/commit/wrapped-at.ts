/** The text on lines of at most `column` characters, broken where an editor that
 *  fills each line breaks them. */
export function wrappedAt(column: number, text: string): string {
	const lines: string[] = [];
	let line = "";

	for (const word of text.split(" ")) {
		if (line && line.length + 1 + word.length > column) {
			lines.push(line);
			line = word;
			continue;
		}

		line = line ? `${line} ${word}` : word;
	}

	return [...lines, line].join("\n");
}
