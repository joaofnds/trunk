import type { FontFamily } from "../command-replies.js";
import { safeInvoke } from "../invoke.js";

/** Empty where the app cannot list the families, which is anywhere but on a
 *  Mac. */
export function listFonts(): Promise<readonly FontFamily[]> {
	return safeInvoke("list_fonts");
}
