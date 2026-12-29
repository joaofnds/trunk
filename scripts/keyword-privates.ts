import ts from "typescript";
import { type CodeFile, placeOf } from "./code-files.js";

/** Only a constructor keeps the word, where it makes a field of what is handed
 *  over and `#` cannot. */
export function keywordPrivates(files: readonly CodeFile[]): string[] {
	return files.flatMap(({ code, nodes }) =>
		nodes
			.filter(isKeywordPrivate)
			.map((member) => `${placeOf(member, code)}: ${member.name?.getText()}`),
	);
}

function isKeywordPrivate(node: ts.Node): node is ts.ClassElement {
	return (
		ts.isClassElement(node) &&
		!ts.isConstructorDeclaration(node) &&
		ts.canHaveModifiers(node) &&
		ts
			.getModifiers(node)
			?.some(({ kind }) => kind === ts.SyntaxKind.PrivateKeyword) === true
	);
}
