import { drawnAttributes } from "./drawn-attributes.js";
import { isStatic } from "./markup-tree.js";

export function staticStyleDirectives(file: string): string[] {
	return drawnAttributes(file)
		.attributes.filter((attribute) => attribute.type === "StyleDirective")
		.filter(
			(directive) =>
				!directive.name.startsWith("--") && isStatic(directive.value),
		)
		.map((directive) => `style:${directive.name}`);
}
