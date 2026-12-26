import { drawnElements } from "./drawn-elements.js";
import { isStatic } from "./markup-tree.js";

export function staticStyleDirectives(source: string): string[] {
	return drawnElements(source)
		.flatMap((element) => element.styleDirectives)
		.filter(
			(directive) =>
				!directive.name.startsWith("--") && isStatic(directive.value),
		)
		.map((directive) => `style:${directive.name}`);
}
