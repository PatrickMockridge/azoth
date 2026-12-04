/**
 * The P&ID edit vocabulary, as the Rust `Command` reads it.
 *
 * One union, hand-mirrored from `crates/azoth-pnid/src/command.rs`; the
 * decoder is not involved because this is the *outgoing* direction. Every
 * command is a structure edit; a refusal comes back as an exception carrying
 * the library's sentence.
 */

export type PnidCommand =
  | {
      command: "place";
      dexpi_class: string;
      x: number;
      y: number;
      tag?: string;
      rotation?: number;
      mirrored?: boolean;
    }
  | { command: "move"; item: string; x: number; y: number }
  | { command: "move_many"; ids: string[]; dx: number; dy: number }
  | { command: "rotate"; item: string; by?: number }
  | { command: "mirror"; item: string }
  | { command: "delete"; id: string }
  | { command: "delete_many"; ids: string[] }
  | { command: "duplicate"; ids: string[]; dx?: number; dy?: number }
  | {
      command: "update_item";
      item: string;
      tag?: string;
      attrs?: Record<string, string>;
    }
  | {
      command: "connect";
      from_item: string;
      from_port: string;
      to_item: string;
      to_port: string;
      line_number?: string;
      fluid_code?: string;
      dn?: string;
      piping_class?: string;
      insulation?: string;
      slope?: string;
    }
  | {
      command: "insert_on_pipe";
      pipe: string;
      x: number;
      y: number;
      dexpi_class?: string;
      item?: string;
      tag?: string;
    }
  | { command: "branch"; pipe: string; x: number; y: number; tag?: string }
  | { command: "set_route"; pipe: string; points?: [number, number][] }
  | { command: "reverse"; id: string }
  | { command: "align_flow" }
  | { command: "set_title_block"; fields: Record<string, string> }
  | { command: "pull_in" };
