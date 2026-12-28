import { type VariantProps, cva } from "class-variance-authority";
import type * as React from "react";

import { cn } from "@/lib/utils";

const buttonVariants = cva(
	"inline-flex shrink-0 cursor-pointer items-center justify-center gap-1.5 whitespace-nowrap rounded-md text-sm leading-none font-medium select-none transition-[color,background-color,scale] duration-150 ease-out disabled:pointer-events-none disabled:opacity-50 [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-[var(--icon-lg)]",
	{
		variants: {
			variant: {
				default: "bg-primary text-primary-foreground hover:bg-(--interactive-accent-hover)",
				destructive:
					"bg-(--status-danger-bg) text-destructive hover:bg-[color-mix(in_srgb,var(--status-danger-fg)_18%,transparent)]",
				secondary: "bg-(--control-fill) text-foreground hover:bg-(--control-fill-hover)",
				ghost: "text-muted-foreground hover:bg-accent hover:text-foreground",
				link: "text-primary underline-offset-4 hover:underline",
			},
			size: {
				default: "h-(--button-height) px-3",
				xs: "h-(--button-height-xs) gap-1 px-2 text-xs [&_svg:not([class*='size-'])]:size-[var(--icon-sm)]",
				sm: "h-(--button-height-sm) px-2.5",
				lg: "h-9 px-4",
				"icon-xs":
					"size-(--button-height-xs) [&_svg:not([class*='size-'])]:size-[var(--icon-sm)]",
				"icon-sm": "size-(--button-height-sm)",
			},
		},
		defaultVariants: {
			variant: "default",
			size: "default",
		},
	},
);

function Button({
	className,
	variant = "default",
	size = "default",
	static: isStatic = false,
	...props
}: React.ComponentProps<"button"> &
	VariantProps<typeof buttonVariants> & {
		/** Disable the subtle scale-on-press feedback. */
		static?: boolean;
	}) {
	return (
		<button
			{...props}
			data-slot="button"
			data-variant={variant}
			data-size={size}
			className={cn(
				buttonVariants({ variant, size, className }),
				!isStatic && "active:scale-[0.96]",
			)}
		/>
	);
}

export { Button, buttonVariants };
