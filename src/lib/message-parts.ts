import { itemAt } from "./item-at.js";

export interface MessageParts {
	readonly summary: string;
	readonly body: string;
}

export function splitMessage(message: string): MessageParts {
	const lines = message.trim().split(/\r?\n/);
	return {
		summary: itemAt(lines, 0),
		body: lines
			.slice(1)
			.join("\n")
			.replace(/^\s*\n/, ""),
	};
}

export function joinMessage({ summary, body }: MessageParts): string {
	const subject = summary.trim();
	const text = body.trim();

	return text ? `${subject}\n\n${text}` : subject;
}
