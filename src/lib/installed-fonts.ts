import { safeInvoke } from "./invoke.js";

/** A font family installed on this machine. */
export interface FontFamily {
	readonly name: string;
	/** Whether its letters and digits are all the same width. */
	readonly monospace: boolean;
}

/** The families installed on this machine, sorted by name. Empty where the app
 *  cannot list them, which is anywhere but on a Mac. */
export function listFonts(): Promise<readonly FontFamily[]> {
	return safeInvoke<FontFamily[]>("list_fonts");
}
