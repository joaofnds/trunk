export function fileOf(lines: readonly string[]): string {
	return `${lines.join("\n")}\n`;
}
