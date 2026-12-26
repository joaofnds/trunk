import { onTestFinished } from "vitest";

/** Puts `value` where `target` holds `name`, until the running test ends. */
export function replaceUntilTestEnds<
	Target extends object,
	Name extends keyof Target & string,
>(target: Target, name: Name, value: Target[Name]): void {
	redefineUntilTestEnds(target, name, { value, writable: true });
}

/** As `replaceUntilTestEnds`, for a property that is read through a getter. */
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
