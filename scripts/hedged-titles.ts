import ts from "typescript";
import { type CodeFile, placeOf } from "./code-files.js";

const HEDGE = /\bshould\b|\.$|^(?:basic case|test \d+|works)$/i;

export function hedgedTitles(files: readonly CodeFile[]): string[] {
	return files.flatMap(({ code, nodes }) =>
		nodes
			.filter(ts.isCallExpression)
			.filter(({ expression }) =>
				/^(?:describe|it|test)\b/.test(expression.getText()),
			)
			.flatMap((call) => call.arguments.slice(0, 1))
			.filter(ts.isStringLiteralLike)
			.filter(({ text }) => HEDGE.test(text))
			.map((title) => `${placeOf(title, code)}: ${title.text}`),
	);
}
