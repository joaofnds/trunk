import { drawnElements } from "./drawn-elements.js";

const BAR = /^(?:min-)?h-bar$/;
const INSET = /^p[xlr]-/;

export function handSetBars(source: string): string[] {
	return drawnElements(source)
		.filter(({ classes }) => classes.some((word) => BAR.test(word)))
		.filter(({ classes }) => classes.includes("shadow-hairline"))
		.flatMap((element) => {
			const insets = element.classes.filter((word) => INSET.test(word));
			return insets.length > 0 ? [element.offence(...insets)] : [];
		});
}
