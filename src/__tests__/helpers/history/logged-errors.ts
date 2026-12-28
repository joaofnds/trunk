import { replaceUntilTestEnds } from "../replace-until-test-ends.js";

export function recordLoggedErrors(): readonly unknown[][] {
	const logged: unknown[][] = [];
	replaceUntilTestEnds(console, "error", (...args: unknown[]) => {
		logged.push(args);
	});

	return logged;
}
