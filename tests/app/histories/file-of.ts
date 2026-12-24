/** The text of a file that holds `lines`, the last one ended as well. */
export function fileOf(lines: readonly string[]): string {
	return `${lines.join("\n")}\n`;
}
