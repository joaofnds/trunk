import { plural } from "../plural.js";

export function hiddenWhitespace(changes: number): string {
	const verb = changes === 1 ? "is" : "are";

	return `${plural(changes, "whitespace change")} ${verb} hidden`;
}
