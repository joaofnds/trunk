export const ILLUSTRATION = "https://trunk-review.test.invalid/history.svg";

export function prose(count: number): string {
	return paragraphs(count).join("\n\n");
}

export function illustrated(count: number): string {
	return paragraphs(count)
		.toSpliced(1, 0, `![Illustration](${ILLUSTRATION})`)
		.join("\n\n");
}

function paragraphs(count: number): string[] {
	const later = Array.from(
		{ length: count - 1 },
		(_, index) => `Paragraph ${index + 2}.`,
	);
	return ["Reply 1", ...later];
}
