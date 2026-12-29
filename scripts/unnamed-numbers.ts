import ts from "typescript";
import { type CodeFile, placeOf } from "./code-files.js";
import { isShippedCode } from "./file-kinds.js";

const KNOWN_TO_EVERY_READER = new Set(["0", "1", "2", "100", "1000"]);

export function unnamedNumbers(files: readonly CodeFile[]): string[] {
	return files
		.filter(({ path }) => path.startsWith("src/") && isShippedCode(path))
		.flatMap(({ code, nodes }) =>
			nodes
				.filter(ts.isNumericLiteral)
				.filter(
					(number) =>
						!KNOWN_TO_EVERY_READER.has(number.text) && !isNamed(number),
				)
				.map((number) => `${placeOf(number, code)}: ${number.getText()}`),
		);
}

function isNamed(number: ts.Node): boolean {
	const holder = number.parent;
	if (ts.isLiteralTypeNode(holder) || ts.isArrayLiteralExpression(holder)) {
		return true;
	}

	if (ts.isVariableDeclaration(holder)) return isConstant(holder);

	if (
		ts.isPropertyAssignment(holder) ||
		ts.isPropertyDeclaration(holder) ||
		ts.isBindingElement(holder) ||
		ts.isParameter(holder)
	) {
		return true;
	}

	return ts.isExpression(holder) && isNamed(holder);
}

function isConstant({ name }: ts.VariableDeclaration): boolean {
	return ts.isIdentifier(name) && name.text === name.text.toUpperCase();
}
