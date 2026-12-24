import { ask } from "../dialog.js";
import { forDisplay, MAX_PATH_CHARS } from "../display-text.js";
import { safeInvoke } from "../invoke.js";
import { pathFromHome } from "../path.js";

/** The repository to open for a folder the user chose: the folder itself, or the
 *  repository it lies inside once the user agrees to open that instead, or null
 *  when they decline. */
export async function repositoryToOpen(
	folder: string,
	isCurrent: () => boolean,
): Promise<string | null> {
	const enclosing = await safeInvoke("enclosing_repository", {
		path: folder,
	});
	if (!isCurrent()) return null;
	if (enclosing === null) return folder;

	const chosen = await shownPath(folder);
	const repository = await shownPath(enclosing);
	if (!isCurrent()) return null;

	const question = `${chosen} is a folder inside the repository ${repository}. Open that repository?`;
	const agreed = await ask(question, {
		title: "Open Repository",
		kind: "info",
		okLabel: "Open Repository",
	});
	return agreed && isCurrent() ? enclosing : null;
}

async function shownPath(path: string): Promise<string> {
	const fromHome = await pathFromHome(path);
	return forDisplay(fromHome, MAX_PATH_CHARS);
}
