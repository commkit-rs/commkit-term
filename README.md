# commkit-term

Allocation-free ANSI/VT terminal input and output for `no_std`.

```rust
use commkit_term::{Action, Attribute, Buffer, Parser, TerminalWrite};
use core::fmt::Write;

fn example() -> core::fmt::Result {
    let mut bytes = [0; 64];
    let mut tx = Buffer::new(&mut bytes);
    tx.position(2, 1)?;
    tx.style(Attribute::Bold)?;
    write!(tx, "Ready")?;
    tx.style(Attribute::Reset)?;

    let mut rx = Parser::new();
    rx.feed(tx.as_bytes(), &mut |action| {
        if let Action::Print(c) = action { /* display c */ }
    });
    Ok(())
}
```

Keep one parser per stream. Any `core::fmt::Write` sink can use `TerminalWrite` directly.
