import { showToast } from "../toast.svelte.js";
import {
	type FontRole,
	type PageFonts,
	pageFonts,
	setPageFonts,
} from "./page-fonts.svelte.js";
import { preference } from "./preferences.js";

/** The family the user chose for each kind of text, undefined for the default.
 *  Each is saved on its own, so that a choice made after the others could not
 *  be read leaves them as they were. */
const fontPreferences = {
	interface: preference("interface_font", savedFamily),
	text: preference("text_font", savedFamily),
	monospace: preference("monospace_font", savedFamily),
};

function savedFamily(saved: unknown): string | undefined {
	return typeof saved === "string" && saved !== "" ? saved : undefined;
}

async function savedFonts(): Promise<PageFonts> {
	const [interfaceFont, text, monospace] = await Promise.all([
		fontPreferences.interface.read(),
		fontPreferences.text.read(),
		fontPreferences.monospace.read(),
	]);

	return { interface: interfaceFont, text, monospace };
}

export async function loadFonts(): Promise<void> {
	try {
		const saved = await savedFonts();
		const chosenMeanwhile = pageFonts();

		setPageFonts({ ...saved, ...chosenMeanwhile });
	} catch {
		showToast("Could not load your fonts", "error");
	}
}

export function chooseFont(role: FontRole, family: string | undefined): void {
	setPageFonts({ ...pageFonts(), [role]: family });
	fontPreferences[role]
		.save(family)
		.catch(() => showToast("Could not save your fonts", "error"));
}
