import { drawnClasses } from "./drawn-attributes.js";

const NOTHING_LEFT_TO_SET =
	/^(?:[mp][trblxyse]?-0|border-(?:0|none)|list-none)$/;

/** Classes that set what Tailwind's reset has already set on every element:
 *  no margin, no padding, no border, and no marker on a list. */
export function resetRepeats(source: string): string[] {
	return drawnClasses(source).filter((word) => NOTHING_LEFT_TO_SET.test(word));
}
