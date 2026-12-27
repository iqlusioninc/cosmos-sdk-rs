//! Rebuild application commitments without opening an application database.

use cosmos_sdk_proofs::commit::{
    CommitId, NameError, StoreInfo, commit_info_hash, sorted_store_infos,
};
use serde_json::Value;

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

fn info(name: &str, version: i64, hash: [u8; 32]) -> StoreInfo {
    StoreInfo {
        name: name.to_owned(),
        commit_id: Some(CommitId { version, hash }),
    }
}

fn root(value: &Value) -> std::result::Result<[u8; 32], Box<dyn std::error::Error>> {
    let mut hash = [0; 32];
    hex::decode_to_slice(value.as_str().ok_or("missing hash")?, &mut hash)?;
    Ok(hash)
}

#[test]
fn matches_go_at_empty_first_and_subsequent_commits() -> Result {
    let fixture: Value = serde_json::from_str(include_str!("fixtures/commit.json"))?;
    let mut count = 0;
    for case in fixture["cases"].as_array().ok_or("missing cases")? {
        for step in case["commits"].as_array().ok_or("missing commits")? {
            let mut stores = Vec::new();
            for store in step["store_infos"].as_array().ok_or("missing store list")? {
                stores.push(info(
                    store["name"].as_str().ok_or("missing store name")?,
                    store["version"].as_i64().ok_or("missing version")?,
                    root(&store["hash_hex"])?,
                ));
            }
            stores.reverse();
            assert_eq!(commit_info_hash(&stores)?, root(&step["app_hash_hex"])?);
            count += 1;
        }
    }
    assert_eq!(count, 4);
    Ok(())
}

#[test]
fn thirty_nine_roots_rebuild_the_osmosis_v33_commitment() -> Result {
    let fixture: Value = serde_json::from_str(include_str!("fixtures/osmosis-79255001.json"))?;
    let mut stores = Vec::new();
    for (name, hash) in fixture["stores"].as_object().ok_or("missing store map")? {
        stores.push(info(name, 79_255_001, root(hash)?));
    }
    assert_eq!(stores.len(), 39);
    let signed = root(&fixture["app_hash"])?;
    stores.rotate_left(17);
    assert_eq!(commit_info_hash(&stores)?, signed);
    let mut sorted = sorted_store_infos(stores)?;
    assert!(sorted.windows(2).all(|p| p[0].name < p[1].name));
    sorted.pop();
    assert_ne!(commit_info_hash(&sorted)?, signed);
    Ok(())
}

#[test]
fn memory_and_persistent_stores_are_distinct() -> Result {
    let zero = CommitId::zero();
    assert!(zero.is_zero());
    let mut store = StoreInfo {
        name: "mem".into(),
        commit_id: None,
    };
    assert_eq!(store.hash(), b"");
    let legacy = commit_info_hash(std::slice::from_ref(&store))?;
    store.commit_id = Some(zero);
    let persistent = commit_info_hash(std::slice::from_ref(&store))?;
    assert_ne!(persistent, legacy);
    store.commit_id = Some(CommitId { version: 7, ..zero });
    assert_eq!(commit_info_hash(&[store])?, persistent);
    Ok(())
}

#[test]
fn reject_the_first_invalid_name_before_sorting() {
    let stores: Vec<_> = ["z", "a", "z", "a", ""]
        .map(|name| info(name, 1, [4; 32]))
        .into();
    let duplicate = NameError::Duplicate("z".into());
    assert_eq!(commit_info_hash(&stores), Err(duplicate.clone()));
    assert_eq!(commit_info_hash(&stores[4..]), Err(NameError::Empty));
    assert_eq!(sorted_store_infos(stores), Err(duplicate));
}

#[test]
fn names_use_protobuf_byte_lengths() {
    let store = info(&"é".repeat(64), 1, [7; 32]);
    let leaf = store.leaf_bytes();
    assert_eq!(&leaf[..2], &[0x80, 1]);
    assert_eq!(&leaf[2..130], store.name.as_bytes());
    assert_eq!(leaf[130], 32);
    assert_eq!(leaf.len(), 163);
}
