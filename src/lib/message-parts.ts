export interface MessageParts {
	readonly summary: string;
	readonly body: string;
}

export function splitMessage(message: string): MessageParts {
	const [summary, ...rest] = message.split("\n");
	return { summary, body: rest.join("\n").replace(/^\n/, "") };
}

export function joinMessage({ summary, body }: MessageParts): string {
	const subject = summary.trim();
	const text = body.trim();
	return text ? `${subject}\n\n${text}` : subject;
}
