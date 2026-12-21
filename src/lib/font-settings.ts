import { type FontRole, pageFonts, setPageFonts } from "./page-fonts.svelte.js";
import { getFonts, setFont } from "./store.js";
import { showToast } from "./toast.svelte.js";

/** Draws the page in the fonts the user saved. When they cannot be read the
 *  defaults stay, and the user is told, since their fonts then appear to have
 *  reset. */
export async function loadFonts(): Promise<void> {
	try {
		const saved = await getFonts();
		const chosenMeanwhile = pageFonts();

		setPageFonts({ ...saved, ...chosenMeanwhile });
	} catch {
		showToast("Could not load your fonts", "error");
	}
}

/** Draws the page in `family`, or in the default when it is undefined, and
 *  saves the choice. One that cannot be saved still holds for this session, and
 *  the user is told it will not survive a relaunch. */
export function chooseFont(role: FontRole, family: string | undefined): void {
	setPageFonts({ ...pageFonts(), [role]: family });
	setFont(role, family).catch(() =>
		showToast("Could not save your fonts", "error"),
	);
}
