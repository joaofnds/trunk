import { MergeEditHistory } from "../../../lib/merge/merge-edit-history.js";

export const original = "a\r\nb\nc\r\nd";

export function afterTwoEdits(): MergeEditHistory {
	const history = new MergeEditHistory();
	const joined = history.read(
		{
			previous: original,
			value: "a\nbc\nd",
			ending: "\r\n",
			range: { start: 3, end: 3 },
		},
		"deleteContentForward",
	);
	history.read(
		{
			previous: joined,
			value: "a\nb!c\nd",
			ending: "\r\n",
			range: { start: 3, end: 4 },
		},
		"insertText",
	);

	return history;
}
