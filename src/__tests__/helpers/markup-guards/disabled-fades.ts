import { drawnClasses } from "./drawn-attributes.js";

const FADE = /(?:^|:)(?:[a-z-]*-)?disabled:(?:.*:)?opacity-/;

export function disabledFades(source: string): string[] {
	return drawnClasses(source).filter((word) => FADE.test(word));
}
