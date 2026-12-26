import { onTestFinished } from "vitest";
import { savedStrings } from "../../../lib/settings/saved-values.js";
import { setUpdateFrozen } from "../../../lib/update-freeze.js";

export const addName = (name: string) => (saved: unknown) => [
	...savedStrings(saved),
	name,
];

export function freezeUntilTestEnds() {
	setUpdateFrozen(true);
	onTestFinished(() => setUpdateFrozen(false));
}
