export function baseLines(): string[] {
	return [
		"one",
		"two",
		"three",
		"four",
		"five",
		"six",
		"seven",
		"eight",
		"nine",
	];
}

export function changedLine(
	lines: string[],
	line: number,
	content: string,
): string[] {
	return lines.with(line - 1, content);
}
