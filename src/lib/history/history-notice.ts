import type { FileHistoryVisit } from "./file-history-visit.svelte.js";
import type { HistoryWords } from "./history-naming.js";
import { refusalDetail } from "./line-author.js";

interface HistoryNotice {
	readonly text: string;
	readonly tone?: "fault" | "busy";
	readonly retries: boolean;
}

type Reading = Pick<FileHistoryVisit, "pressed" | "status" | "changes">;

export function historyNotice(
	visit: Reading,
	words: HistoryWords,
): HistoryNotice | null {
	const press = visit.pressed?.state;
	if (press?.status === "failed") return failed(press.message);

	if (visit.status?.status === "failed") return failed(visit.status.message);

	if (press?.status === "refused") {
		return { text: refusalDetail(press.reason), tone: "fault", retries: false };
	}

	if (isReading(visit)) {
		return { text: words.reading, tone: "busy", retries: false };
	}

	const text = whyNoneListed(visit, words);

	return text === null ? null : { text, retries: false };
}

export function isReading(visit: Reading): boolean {
	return (
		visit.pressed?.state.status === "pressing" ||
		visit.status?.status === "loading"
	);
}

function failed(message: string): HistoryNotice {
	return { text: message, tone: "fault", retries: true };
}

function whyNoneListed(visit: Reading, words: HistoryWords): string | null {
	const press = visit.pressed?.state;
	if (press?.status === "pressed" && press.starts.length === 0) {
		return words.uncommitted;
	}

	if (press?.status === "pressed" && press.starts.length > 1) {
		return "Multiple parents contributed. Open one side to trace it.";
	}

	if (visit.status?.status === "ready" && visit.changes.length === 0) {
		return words.nothing;
	}

	return null;
}
