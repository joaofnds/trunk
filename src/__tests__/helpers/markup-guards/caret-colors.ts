import { cssOf } from "../../../../scripts/frontend-sources.js";
import { drawnAttributes, drawnClasses } from "./drawn-attributes.js";

const CARET_UTILITY = /(?:^|:)caret-/;
const TEXT_CARET = /(?:^|:)caret-text$/;
const CARET_DECLARATION = /caret-color\s*:\s*([^;}]+)/g;

export function caretColors(source: string): string[] {
	const directives = drawnAttributes(source)
		.attributes.filter((attribute) => attribute.type === "StyleDirective")
		.filter((directive) => directive.name === "caret-color")
		.map((directive) => `style:${directive.name}`);
	const utilities = drawnClasses(source).filter(
		(word) => CARET_UTILITY.test(word) && !TEXT_CARET.test(word),
	);
	const declarations = Array.from(
		cssOf("Component.svelte", { source }).matchAll(CARET_DECLARATION),
	)
		.map(([, value]) => value.trim())
		.filter((value) => value !== "var(--color-text)")
		.map((value) => `caret-color: ${value}`);

	return [...directives, ...utilities, ...declarations];
}
