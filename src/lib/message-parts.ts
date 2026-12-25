/** A commit message as two fields hold it. */
export interface MessageParts {
	readonly summary: string;
	readonly body: string;
}

/** A message's first line, and what follows the blank line after it. */
export function splitMessage(message: string): MessageParts {
	const [summary, ...rest] = message.split("\n");
	return { summary, body: rest.join("\n").replace(/^\n/, "") };
}

export function joinMessage({ summary, body }: MessageParts): string {
	const subject = summary.trim();
	const text = body.trim();
	return text ? `${subject}\n\n${text}` : subject;
}
