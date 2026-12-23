import { popupMenu } from "../native-menu.js";

/** Shows the actions on the source lines a block of a rendered document shows:
 *  the lines themselves, in the source view. Text the reader selected keeps its
 *  Copy, which the system's menu would have offered. */
export async function showBlockSourceMenu({
	show,
	copies,
}: {
	show: () => void;
	/** The reader has selected text to copy. */
	copies: boolean;
}): Promise<void> {
	await popupMenu([
		copies ? [{ system: "Copy" }] : [],
		[{ text: "Show in source", action: show }],
	]);
}
