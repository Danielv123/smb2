//! Read, stream, and notification checks against a temporary Windows SMB share.

use std::path::PathBuf;
use std::time::Duration;

use smb2::ListOptions;

#[tokio::test]
#[ignore]
async fn windows_server_lists_streams_and_reports_changes() {
    let root = PathBuf::from(std::env::var("SMB2_TEST_LOCAL_ROOT").unwrap());
    let host = std::env::var("SMB2_TEST_LOCAL_HOST").unwrap();
    let user = std::env::var("SMB2_TEST_LOCAL_USER").unwrap();
    let pass = std::env::var("SMB2_TEST_LOCAL_PASS").unwrap();
    let share = std::env::var("SMB2_TEST_LOCAL_SHARE").unwrap();

    std::fs::write(root.join("sample.txt"), b"sample").unwrap();
    std::fs::write(root.join("sample.txt:meta"), b"tag").unwrap();

    let mut client = smb2::connect(&host, &user, &pass).await.unwrap();
    let mut tree = client.connect_share(&share).await.unwrap();
    for options in [ListOptions::new(), ListOptions::new().index_numbers(true)] {
        let entries = client
            .list_directory_with(&mut tree, "", options)
            .await
            .unwrap();
        assert!(entries.iter().any(|entry| entry.name == "sample.txt"));
    }

    let streams = client.list_streams(&mut tree, "sample.txt").await.unwrap();
    assert!(streams
        .iter()
        .any(|stream| stream.name == "meta" && stream.size == 3));

    let mut watcher = client.watch(&tree, "", false).await.unwrap();
    let task = tokio::spawn(async move {
        let result = watcher.next_events().await;
        (result, watcher)
    });
    tokio::time::sleep(Duration::from_secs(1)).await;
    std::fs::write(root.join("watched.txt"), b"changed").unwrap();
    let (events, watcher) = tokio::time::timeout(Duration::from_secs(10), task)
        .await
        .unwrap()
        .unwrap();
    assert!(events
        .unwrap()
        .iter()
        .any(|event| event.filename == "watched.txt"));
    watcher.close().await.unwrap();
}
