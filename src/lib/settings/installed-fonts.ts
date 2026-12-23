import type { FontFamily } from "../command-replies.js";
import { safeInvoke } from "../invoke.js";

/** The families installed on this machine, sorted by name. Empty where the app
 *  cannot list them, which is anywhere but on a Mac. */
export function listFonts(): Promise<readonly FontFamily[]> {
	return safeInvoke("list_fonts");
}
