import type { EditsInTheWay } from "../command-arguments.js";
import { ask } from "../dialog.js";
import { forDisplay } from "../display-text.js";
import { TrunkError } from "../trunk-error.js";

/** Null when the user keeps the edits where they are. Edits that are in nobody's way
 *  ride along unasked. */
export async function bringingEditsAlong<T>(
	destination: string,
	checkOut: (editsInTheWay: EditsInTheWay) => Promise<T>,
): Promise<T | null> {
	try {
		return await checkOut("refuse");
	} catch (error) {
		if (!(error instanceof TrunkError && error.code === "dirty_workdir")) {
			throw error;
		}

		const agreed = await ask(
			[
				error.message,
				"",
				`Trunk can stash all your changes, check out '${forDisplay(destination)}' and put them back there. If they conflict with it, the stash is kept.`,
			],
			{
				title: "Changes in the Way",
				kind: "warning",
				okLabel: "Bring Changes Along",
			},
		);

		return agreed ? checkOut("autostash") : null;
	}
}
