/**
 * The P&ID edit vocabulary, as the Rust `Command` reads it.
 *
 * One union, hand-mirrored from `crates/azoth-pnid/src/command.rs`; the
 * decoder is not involved because this is the *outgoing* direction. Every
 * command is a structure edit; a refusal comes back as an exception carrying
 * the library's sentence.
 */

export interface PnidBubbleUpdate {
  attached_to?: string;
  signal_to?: string;
  attached_port?: string;
  kind?: string;
  voting?: string;
  sil?: string;
  tag?: string;
  first?: string;
  succ?: string;
  loop?: string;
  sensor_tag?: string;
  actuator_tag?: string;
  modifier?: string;
  location?: string;
  x?: number;
  y?: number;
}

export interface PnidNoteUpdate {
  text?: string;
  number?: string;
  size?: number;
  x?: number;
  y?: number;
  about?: string[];
}

export type PnidCommand =
  | {
      command: "place";
      dexpi_class: string;
      x: number;
      y: number;
      tag?: string;
      rotation?: number;
      mirrored?: boolean;
      actuated?: boolean;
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
      actuated?: boolean;
    }
  | { command: "branch"; pipe: string; x: number; y: number; tag?: string }
  | { command: "set_route"; pipe: string; points?: [number, number][] }
  | { command: "reverse"; id: string }
  | { command: "align_flow" }
  | { command: "set_title_block"; fields: Record<string, string> }
  | { command: "pull_in" }
  | { command: "update_pipe"; pipe: string; set: Record<string, string> }
  | {
      command: "batch";
      changes: { kind: string; id: string; set: Record<string, string> }[];
    }
  | {
      command: "add_nozzle";
      item: string;
      name: string;
      side: string;
      dx: number;
      dy: number;
      nozzle_class?: string;
    }
  | { command: "remove_nozzle"; item: string; name: string }
  | {
      command: "update_nozzle";
      item: string;
      name: string;
      sub_tag?: string;
      nozzle_class?: string;
    }
  | {
      command: "add_bubble";
      tag: string;
      first?: string;
      succ?: string;
      x: number;
      y: number;
      attached_to?: string;
      attached_port?: string;
      modifier?: string;
      signal_to?: string;
      loop?: string;
      panel?: boolean;
      kind?: string;
    }
  | { command: "update_bubble"; bubble: string; set: PnidBubbleUpdate }
  | { command: "add_signal"; source: string; target: string }
  | { command: "add_trip"; text: string; x: number; y: number; from?: string }
  | { command: "update_trip"; trip: string; text?: string; x?: number; y?: number }
  | {
      command: "add_note";
      text: string;
      x: number;
      y: number;
      number?: string;
      size?: number;
    }
  | { command: "update_note"; note: string; set: PnidNoteUpdate }
  | { command: "actuate"; valve: string; actuator?: string }
  | {
      command: "wire";
      bubble: string;
      kind: "measure" | "signal" | "link";
      pipe?: string;
      item?: string;
      port?: string;
      x?: number;
      y?: number;
      target?: string;
    }
  | {
      command: "add_nozzle_at";
      item: string;
      x: number;
      y: number;
      nozzle_class?: string;
    }
  | {
      command: "set_off_page";
      item: string;
      number?: string;
      ref_drawing?: string;
      ref_connector?: string;
      ref_item?: string;
      linked_persistent?: string;
    };
