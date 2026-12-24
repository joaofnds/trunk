import { readFileSync } from "node:fs";
import { parse } from "svelte/compiler";
import { words } from "./class-strings.js";
import { drawnAttributes } from "./drawn-attributes.js";

/** Every caret color a component sets other than the text color, in a class,
 *  a style directive or its own `<style>`, since a field inherits its caret
 *  color from any element around it. */
export function caretColors(file: string): string[] {
	const source = readFileSync(file, "utf8");
	const ast = parse(source, { modern: true });
	const { attributes, bindings } = drawnAttributes(file);
	const found: string[] = [];
	for (const attribute of attributes) {
		if (
			attribute.type === "StyleDirective" &&
			attribute.name === "caret-color"
		) {
			found.push("style:caret-color");
		}
		if (attribute.type !== "Attribute" || attribute.name !== "class") continue;
		found.push(
			...words(attribute.value, bindings).filter(
				(word) =>
					/(?:^|:)caret-/.test(word) && !/(?:^|:)caret-text$/.test(word),
			),
		);
	}
	const styles = ast.css
		? source.slice(ast.css.content.start, ast.css.content.end)
		: "";
	for (const [, value] of styles.matchAll(/caret-color\s*:\s*([^;}]+)/g)) {
		if (value.trim() !== "var(--color-text)") {
			found.push(`caret-color: ${value.trim()}`);
		}
	}
	return found;
}
