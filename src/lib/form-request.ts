export interface FormField {
	readonly key: string;
	readonly label: string;
	readonly placeholder?: string;
	readonly multiline?: boolean;
	readonly required?: boolean;
	readonly defaultValue?: string;
}

/** Keeps the form open, with the reason under the field it is about. */
export interface FieldRefusal {
	readonly field: string;
	readonly reason: string;
}

export interface FormRequest {
	readonly title: string;
	/** The commit the form was opened on, named under its title. */
	readonly commit?:
		| { readonly short_oid: string; readonly summary: string }
		| undefined;
	readonly confirmLabel: string;
	readonly fields: readonly FormField[];
	readonly onsubmit: (values: FormValues) => Promise<FieldRefusal | null>;
}

/** Under each field's key. */
export type FormValues = Readonly<Record<string, string>>;

export function typedInto(values: FormValues, key: string): string {
	const value = values[key];
	if (value === undefined) throw new Error(`the form has no field ${key}`);

	return value;
}
