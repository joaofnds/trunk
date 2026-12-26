import { popupMenu } from "../../lib/native-menu.js";
import { repliesShown } from "./replies-shown.js";
import type { RepositoryReadHost } from "./repository-read-host.js";

export const doNothing = () => {};

export async function chooseFromMenu(
	click: MouseEvent,
	host: RepositoryReadHost,
	text: string,
	action: () => unknown,
) {
	await popupMenu([[{ text, action }]], click);
	host.contextMenu.choose(text);
	await repliesShown();
}
