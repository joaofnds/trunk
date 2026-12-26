import {
	buildQueries,
	type Matcher,
	type MatcherOptions,
	queryAllByAttribute,
} from "@testing-library/svelte";

export const [
	queryByTooltip,
	getAllByTooltip,
	getByTooltip,
	findAllByTooltip,
	findByTooltip,
] = buildQueries(
	(within: HTMLElement, text: Matcher, options?: MatcherOptions) =>
		queryAllByAttribute("data-tooltip", within, text, options),
	(_, text) => `Found several elements whose tooltip is ${text}`,
	(_, text) => `Found no element whose tooltip is ${text}`,
);
