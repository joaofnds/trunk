import { drawnElements } from "./drawn-elements.js";

const TYPE = new Set(["font-size", "font-weight"]);

export function handSetType(source: string): string[] {
	return drawnElements(source).flatMap((element) =>
		element.styleDirectives
			.filter((directive) => TYPE.has(directive.name))
			.map((directive) => element.offence(`style:${directive.name}`)),
	);
}
