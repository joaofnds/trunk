import { always, eventually, next, now } from "@antithesishq/bombadil";
import { isAction } from "@antithesishq/bombadil/actions";
import {
	type ActionTemplate,
	actions,
	extract,
	weighted,
} from "@antithesishq/bombadil/browser";
import {
	clicks,
	hovers,
	inputs,
	scroll,
} from "@antithesishq/bombadil/browser/defaults/actions";

export {
	noConsoleErrors,
	noHttpErrorCodes,
	noUncaughtExceptions,
	noUnhandledPromiseRejections,
} from "@antithesishq/bombadil/browser/defaults";

const LEAVES_THE_REPOSITORY = ["New tab", "Close tab"];
const SECONDS_TO_OPEN = 30;

const showsTheRepository = extract(
	(state) => state.document.querySelector("main") !== null,
);

export const opensTheRepository = eventually(
	() => showsTheRepository.current,
).within(SECONDS_TO_OPEN, "seconds");

export const staysInTheRepository = always(
	now(() => showsTheRepository.current).implies(
		next(() => showsTheRepository.current),
	),
);

export const waitsForTheRepository = actions(() => ["Wait"]).when(
	() => !showsTheRepository.current,
);

export const usesTheRepository = weighted([
	[100, clicks.filter(staysInside)],
	[40, inputs],
	[10, scroll],
	[10, hovers],
]);

function staysInside(action: ActionTemplate): boolean {
	if (!isAction(action, "Click")) {
		return true;
	}

	const name = action.Click.fingerprint.accessibleName;

	return name === null || !LEAVES_THE_REPOSITORY.includes(name);
}
