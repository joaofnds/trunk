import { onTestFinished } from "vitest";

export function replaceUntilTestEnds<
	Target extends object,
	Name extends keyof Target & string,
>(target: Target, name: Name, value: Target[Name]): void {
	redefineUntilTestEnds(target, name, { value, writable: true });
}

export function redefineUntilTestEnds(
	target: object,
	name: string,
	descriptor: PropertyDescriptor,
): void {
	const replaced = Object.getOwnPropertyDescriptor(target, name);
	Object.defineProperty(target, name, { configurable: true, ...descriptor });

	onTestFinished(() => {
		if (replaced) Object.defineProperty(target, name, replaced);
		else Reflect.deleteProperty(target, name);
	});
}
