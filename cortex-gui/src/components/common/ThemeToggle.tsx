import { For, Show, type Component } from "solid-js";
import { useTheme, type Theme } from "../../lib/theme";
import { DropdownMenu } from "@kobalte/core";
import { Sun, Moon, Monitor } from "./Icons";

const THEME_ICONS: Record<Theme, any> = {
  light: Sun,
  dark: Moon,
  system: Monitor,
};

const THEME_LABELS: Record<Theme, string> = {
  light: "Light",
  dark: "Dark",
  system: "System",
};

const THEME_OPTIONS: Theme[] = ["light", "dark", "system"];

export const ThemeToggle: Component = () => {
  const { theme, setTheme } = useTheme();

  return (
    <DropdownMenu.Root>
      <DropdownMenu.Trigger
        class="rounded-md p-2 hover:bg-accent focus-visible-ring"
        aria-label="Toggle theme"
      >
        {(() => {
          const Icon = THEME_ICONS[theme()];
          return <Icon />;
        })()}
      </DropdownMenu.Trigger>
      <DropdownMenu.Portal>
        <DropdownMenu.Content class="min-w-[120px] rounded-md border bg-popover p-1 shadow-md">
          <For each={THEME_OPTIONS}>
            {(option) => {
              const OptionIcon = THEME_ICONS[option];
              return (
                <DropdownMenu.Item
                  class="flex items-center gap-2 rounded px-2 py-1.5 cursor-pointer hover:bg-accent focus-visible-ring"
                  onSelect={() => setTheme(option)}
                >
                  <OptionIcon aria-hidden="true" />
                  <span>{THEME_LABELS[option]}</span>
                  <Show when={theme() === option}>
                    <span class="ml-auto text-primary" aria-hidden="true">
                      ✓
                    </span>
                  </Show>
                </DropdownMenu.Item>
              );
            }}
          </For>
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
};
