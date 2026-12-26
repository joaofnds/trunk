import { drawnAttributes } from "./drawn-attributes.js";
import { isStatic } from "./markup-tree.js";

export function staticStyleDirectives(source: string): string[] {
	return drawnAttributes(source)
		.attributes.filter((attribute) => attribute.type === "StyleDirective")
		.filter(
			(directive) =>
				!directive.name.startsWith("--") && isStatic(directive.value),
		)
		.map((directive) => `style:${directive.name}`);
}
