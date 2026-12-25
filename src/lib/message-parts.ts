export interface MessageParts {
	readonly summary: string;
	readonly body: string;
}

export function splitMessage(message: string): MessageParts {
	const [summary, ...rest] = message.trim().split(/\r?\n/);
	return { summary, body: rest.join("\n").replace(/^\s*\n/, "") };
}

export function joinMessage({ summary, body }: MessageParts): string {
	const subject = summary.trim();
	const text = body.trim();
	return text ? `${subject}\n\n${text}` : subject;
}
