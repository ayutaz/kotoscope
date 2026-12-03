/** A tab's controller. `show` is called each time the tab becomes visible. */
export interface View {
  show(): Promise<void>;
}
