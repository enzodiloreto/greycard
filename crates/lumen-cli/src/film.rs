//! `lumen film`: film emulation pack status, profile listing, and
//! fetching into the user's cache (§925).

use anyhow::Result;

use crate::common::megabytes;

pub(crate) fn film(fetch: bool) -> Result<()> {
    let status = lumen_engine::film::pack_status();
    println!("pack          {}", status.id);
    if let Some(dir) = &status.dir {
        println!("path          {}", dir.display());
    }
    println!("size          {} MB", megabytes(status.bytes));
    println!(
        "license       {} <{}>",
        lumen_engine::film::ATTRIBUTION,
        lumen_engine::film::LICENSE_URL
    );
    println!(
        "status        {}",
        if status.installed {
            format!(
                "installed ({} films, {} print stocks)",
                status.films.len(),
                status.prints.len()
            )
        } else if let Some(err) = &status.error {
            format!("invalid ({err})")
        } else {
            "not installed".to_string()
        }
    );

    if fetch {
        if status.installed {
            println!("already installed; nothing to fetch");
            return Ok(());
        }
        let dir = lumen_engine::film::fetch_default_pack(|p| {
            if let Some(pct) = (p.done_bytes * 100).checked_div(p.total_bytes) {
                eprint!(
                    "\rdownloading film pack: {pct}% ({}/{} files)",
                    p.files_done, p.files_total
                );
            }
        })?;
        eprintln!();
        println!("fetched into {}", dir.display());
        return Ok(());
    }

    if status.installed {
        println!();
        println!("films:");
        for s in &status.films {
            let kind = if s.is_slide { "slide" } else { "negative" };
            println!("  {:34}  {} ({kind})", s.id, s.name);
        }
        println!();
        println!("print stocks:");
        for s in &status.prints {
            println!("  {:34}  {}", s.id, s.name);
        }
    } else {
        println!();
        println!(
            "run `lumen film --fetch` to download, or place a verified pack at the path above"
        );
    }
    Ok(())
}
